//! Reopen rows written using the pre-existing schema admission path.

use ic_db::{Batch, Entity, Schema, testing::Fixture};
use ic_db_schema_owner_producer::{
    model::Accounts,
    model::{hub::User, shard::Entry},
};

#[test]
fn existing_rows_reopen_under_the_producer_export() {
    let fixture = Fixture::new("probe.account.v1");
    let schema = Schema::new(&[User::SCHEMA, Entry::SCHEMA]).unwrap();
    assert_eq!(schema.fingerprint(), Accounts::compiled().fingerprint());
    let user = User { id: 42 };
    let mut db = fixture.create(schema, [7; 16]).unwrap();
    let mut batch = Batch::new();
    batch.insert(&user).unwrap();
    db.commit(batch).unwrap();
    drop(db);
    assert!(matches!(
        fixture.open(Schema::new(&[User::SCHEMA]).unwrap()),
        Err(ic_db::Error::IncompatibleSchema)
    ));
    let stored = fixture
        .open(Accounts::compiled())
        .unwrap()
        .get::<User>(42)
        .unwrap()
        .unwrap();
    assert_eq!(stored.encode().unwrap(), user.encode().unwrap());
}

#[test]
fn host_reopens_only_the_selected_canisters_allocations() {
    use ic_db::{CanisterSession, CompiledCanister, Database, DatabaseSession};
    use ic_db_schema_owner_producer::model::{
        AuditEvent, AuditEventByRevision, Hub, Revision, Shard, editor, generation,
    };
    use ic_storage::{
        AllocationGrants, GenericAllocationPolicy, MemoryAuthority, MemoryRequest, MemoryRuntime,
        SealedDeclarationSnapshot, StableKey, VectorMemory,
    };

    assert_eq!(Shard::STORES.len(), 1);
    assert_eq!(Shard::STORES[0].key, "probe.shard.v1");
    let [accounts, audit] = Hub::STORES else {
        panic!("hub must own exactly two stores")
    };
    assert_eq!(
        [accounts.key, audit.key],
        ["probe.account.v1", "probe.audit.v1"]
    );
    let backing = VectorMemory::default();
    let requests = Hub::STORES
        .iter()
        .map(|store| MemoryRequest::new("hub", store.key).unwrap())
        .collect();
    let declarations = SealedDeclarationSnapshot::new(requests).unwrap();
    let grants =
        AllocationGrants::new(vec![MemoryAuthority::new("hub", "probe.").unwrap()]).unwrap();
    let open_runtime = || {
        let mut runtime = MemoryRuntime::new(backing.clone()).unwrap();
        runtime
            .bootstrap(&declarations, &grants, &GenericAllocationPolicy)
            .unwrap();
        runtime
    };
    let accounts_key = StableKey::parse(accounts.key).unwrap();
    let audit_key = StableKey::parse(audit.key).unwrap();
    {
        let runtime = open_runtime();
        assert!(
            runtime
                .open_memory(&StableKey::parse(Shard::STORES[0].key).unwrap())
                .is_err()
        );
        assert!(
            Database::open(runtime.open_memory(&audit_key).unwrap(), (audit.schema)()).is_err()
        );
        let db = CanisterSession::<Hub>::try_attach(|store| {
            let memory = runtime
                .open_memory(&StableKey::parse(store.key).unwrap())
                .unwrap();
            let incarnation = if store.key == accounts.key {
                [1; 16]
            } else {
                [2; 16]
            };
            Database::create(memory, (store.schema)(), incarnation).map(DatabaseSession::new)
        })
        .unwrap();
        let revisions = || {
            [
                db.revision::<User>().unwrap(),
                db.revision::<Entry>().unwrap(),
                db.revision::<AuditEvent>().unwrap(),
            ]
        };
        let events = db.query::<AuditEvent>();
        let mut batch = db.batch();
        batch.insert_input(User::insert().id(42)).unwrap();
        batch.insert(&Entry { id: 42 }).unwrap();
        assert_eq!(batch.remaining_mutations(), Batch::MAX_MUTATIONS - 2);
        assert!(db.get::<User>(42).unwrap().is_none());
        assert_eq!(revisions(), [0, 0, 0]);
        assert_eq!(batch.commit_returning::<User>(42).unwrap().id, 42);
        assert_eq!(revisions(), [1, 1, 0]);
        let mut refused = db.batch();
        refused.delete::<Entry>(42).unwrap();
        refused.insert(&User { id: 42 }).unwrap();
        assert!(matches!(refused.commit(), Err(ic_db::Error::Exists)));
        assert_eq!(revisions(), [1, 1, 0]);
        let event = db
            .insert_input(AuditEvent::insert().id(42).revision(Revision(9)))
            .unwrap();
        assert_eq!(event.revision, Revision(9));
        assert_eq!(revisions(), [1, 1, 1]);
        assert!(matches!(
            db.insert_input(AuditEvent::insert().id(42).revision(Revision(10))),
            Err(ic_db::Error::Exists)
        ));
        assert_eq!(events.try_one().unwrap().unwrap().revision, Revision(9));
        let mut batch = db.batch();
        batch
            .upsert(&AuditEvent {
                id: 7,
                revision: Revision(70),
            })
            .unwrap();
        assert_eq!(
            batch.commit_returning::<AuditEvent>(7).unwrap().revision,
            Revision(70)
        );
        let stored = db
            .upsert(&AuditEvent {
                id: 7,
                revision: Revision(71),
            })
            .unwrap();
        assert_eq!(db.get::<AuditEvent>(7).unwrap(), Some(stored));
        let mut family = db.batch();
        family.insert(&generation::AuditEvent { id: 42 }).unwrap();
        family
            .insert(&editor::AuditEvent {
                id: 7,
                source_id: 42,
            })
            .unwrap();
        family.commit().unwrap();
        let mut deletion = db.batch();
        let page = deletion
            .delete_page::<editor::AuditEvent>(editor::AuditEvent::SOURCE_ID, 42_u64, 100)
            .unwrap();
        assert!(page.exhausted);
        assert_eq!(page.staged, 1);
        deletion.delete::<generation::AuditEvent>(42).unwrap();
        deletion.commit().unwrap();
    }
    let runtime = open_runtime();
    assert!(matches!(
        Database::open(
            runtime.open_memory(&accounts_key).unwrap(),
            (audit.schema)()
        ),
        Err(ic_db::Error::IncompatibleSchema)
    ));
    let reopen = |store: &ic_db::CompiledStore| {
        let memory = runtime
            .open_memory(&StableKey::parse(store.key).unwrap())
            .unwrap();
        Database::open(memory, (store.schema)()).map(DatabaseSession::new)
    };
    let failed = CanisterSession::<Hub>::try_attach(|store| {
        if store.key == audit.key {
            return Err(ic_db::Error::Maintenance);
        }
        reopen(store)
    });
    assert!(matches!(failed, Err(ic_db::Error::Maintenance)));
    let db = CanisterSession::<Hub>::try_attach(reopen).unwrap();
    let browse = [ic_db::BrowseStore {
        key: audit.key,
        entities: &[ic_db::BrowseEntity {
            entity: AuditEvent::SCHEMA.name,
            fields: &["id", "revision"],
        }],
    }];
    let page = db
        .browse_page(&browse, audit.key, AuditEvent::SCHEMA.name, None, 2, 64)
        .unwrap();
    assert_eq!(page.fingerprint, (audit.schema)().fingerprint());
    assert_eq!(page.rows().collect::<Result<Vec<_>, _>>().unwrap().len(), 2);
    for key in [accounts.key, "missing"] {
        assert!(matches!(
            db.browse_page(&browse, key, AuditEvent::SCHEMA.name, None, 2, 64),
            Err(ic_db::Error::UnknownEntity)
        ));
    }
    assert_eq!(db.get::<Entry>(42).unwrap().unwrap().id, 42);
    assert_eq!(db.query::<User>().try_one().unwrap().unwrap().id, 42);
    assert_eq!(
        db.get::<AuditEvent>(42).unwrap().unwrap().revision,
        Revision(9)
    );
    db.replace(&AuditEvent {
        id: 42,
        revision: Revision(10),
    })
    .unwrap();
    let key = AuditEventByRevision {
        revision: Revision(10),
    };
    assert_eq!(db.get_unique(&key).unwrap().unwrap().id, 42);
    assert!(matches!(
        db.insert_if_absent::<AuditEventByRevision>(
            AuditEvent::insert().id(1).revision(Revision(10))
        ),
        Ok(ic_db::InsertOutcome::AlreadyPresent)
    ));
    db.clone().delete::<User>(42).unwrap();
    assert_eq!(db.revision::<User>().unwrap(), 2);
    assert_eq!(db.revision::<Entry>().unwrap(), 1);
    assert!(db.get::<User>(42).unwrap().is_none());
    let keys = [42, 1, 42];
    assert!(
        db.get_many::<User>(&keys)
            .fetch()
            .unwrap()
            .iter()
            .all(Option::is_none)
    );
    assert_eq!(
        db.get_many::<AuditEvent>(&keys)
            .select(|row| row.revision)
            .fetch()
            .unwrap(),
        [Some(Revision(10)), None, Some(Revision(10))]
    );
    let revisions: Vec<_> = db
        .get_many::<AuditEvent>(&keys.map(ic_db::Id::<AuditEvent>::from_key))
        .fetch()
        .unwrap()
        .into_iter()
        .map(|event| event.map(|event| event.revision))
        .collect();
    assert_eq!(revisions, [Some(Revision(10)), None, Some(Revision(10))]);
    assert!(matches!(
        db.get_many::<AuditEvent>(&[42; 129]).fetch(),
        Err(ic_db::Error::Limit)
    ));
    assert_eq!(
        db.get::<AuditEvent>(42).unwrap().unwrap().revision,
        Revision(10)
    );
}

#[test]
fn single_store_root_reopens_its_original_key_and_row() {
    use ic_db::{CanisterSession, CompiledCanister, DatabaseSession};
    use ic_db_schema_owner_producer::model::{Revision, Shard, ShardRecord};

    let [store] = Shard::STORES else {
        panic!("expected one shard store")
    };
    let fixture = Fixture::new(store.key);
    let reopen = || {
        CanisterSession::<Shard>::try_attach(|store| {
            fixture.open((store.schema)()).map(DatabaseSession::new)
        })
    };
    assert!(reopen().is_err());
    let session = CanisterSession::<Shard>::try_attach(|store| {
        fixture
            .create((store.schema)(), [3; 16])
            .map(DatabaseSession::new)
    })
    .unwrap();
    session
        .insert(&ShardRecord {
            id: 42,
            revision: Revision(7),
        })
        .unwrap();
    drop(session);
    let stored = reopen().unwrap().get::<ShardRecord>(42).unwrap().unwrap();
    assert_eq!(stored.revision, Revision(7));
}

#[test]
fn namespace_qualifies_storage_inspection_and_typed_references() {
    use ic_db::Error;
    use ic_db_schema_owner_producer::model::{
        AuditEvent, AuditStore, Revision, editor, generation,
    };

    let compiled = AuditStore::compiled();
    for name in ["AuditEvent", "Editor.AuditEvent", "Generation.AuditEvent"] {
        let view = compiled.describe(Some(name)).unwrap();
        assert_eq!(view.entities.len(), 1);
        assert_eq!(view.entities[0].name, name);
    }
    assert!(compiled.describe(Some("generation.AuditEvent")).is_err());
    assert!(Schema::new(&[editor::AuditEvent::SCHEMA, AuditEvent::SCHEMA]).is_err());
    assert!(
        Schema::new(&[
            generation::AuditEvent::SCHEMA,
            generation::AuditEvent::SCHEMA
        ])
        .is_err()
    );

    let fixture = Fixture::new("probe.audit.v1");
    let mut db = fixture.create(compiled, [4; 16]).unwrap();
    let mut batch = Batch::new();
    batch
        .insert_input(AuditEvent::insert().id(1).revision(Revision(9)))
        .unwrap();
    batch
        .insert_input(editor::AuditEvent::insert().id(1).source_id(1))
        .unwrap();
    batch
        .insert_input(generation::AuditEvent::insert().id(1))
        .unwrap();
    db.commit(batch).unwrap();
    let mut blocked = Batch::new();
    blocked.delete::<generation::AuditEvent>(1).unwrap();
    assert!(matches!(db.commit(blocked), Err(Error::ReferenceViolation)));
    let mut allowed = Batch::new();
    allowed.delete::<AuditEvent>(1).unwrap();
    db.commit(allowed).unwrap();
    drop(db);
    let db = fixture.open(AuditStore::compiled()).unwrap();
    assert!(db.get::<AuditEvent>(1).unwrap().is_none());
    assert_eq!(
        db.query::<editor::AuditEvent>()
            .try_one()
            .unwrap()
            .unwrap()
            .source_id,
        1
    );
    assert!(db.get::<generation::AuditEvent>(1).unwrap().is_some());
}

#[test]
fn changing_a_populated_entity_namespace_requires_a_schema_transition() {
    use ic_db::{EntitySchema, Error};
    use ic_db_schema_owner_producer::model::generation::AuditEvent;

    static QUALIFIED: EntitySchema = EntitySchema {
        name: "Editor.AuditEvent",
        id: ic_db::__private::handle("Editor.AuditEvent"),
        ..*AuditEvent::SCHEMA
    };

    let fixture = Fixture::new("probe.audit.v1");
    let original = || Schema::new(&[AuditEvent::SCHEMA]).unwrap();
    let mut db = fixture.create(original(), [5; 16]).unwrap();
    let mut batch = Batch::new();
    batch.insert(&AuditEvent { id: 42 }).unwrap();
    db.commit(batch).unwrap();
    drop(db);
    assert!(matches!(
        fixture.open(Schema::new(&[&QUALIFIED]).unwrap()),
        Err(Error::IncompatibleSchema)
    ));
    assert_eq!(
        fixture
            .open(original())
            .unwrap()
            .get::<AuditEvent>(42)
            .unwrap()
            .unwrap()
            .id,
        42
    );
}

#[test]
fn weak_history_survives_absent_targets_and_atomic_deletion() {
    use ic_db_schema_owner_producer::model::{AuditStore, generation::AuditEvent, history};
    // Weak annotations describe existing bytes and need no target store at open.
    let annotated = history::User::SCHEMA;
    let plain_fields = annotated
        .fields
        .iter()
        .map(|field| ic_db::FieldSchema {
            weak_reference: None,
            ..*field
        })
        .collect::<Vec<_>>()
        .leak();
    let plain = Box::leak(Box::new(ic_db::EntitySchema {
        fields: plain_fields,
        ..*annotated
    }));
    assert_eq!(
        Schema::new(&[plain]).unwrap().fingerprint(),
        Schema::new(&[annotated]).unwrap().fingerprint()
    );

    let fixture = Fixture::new("probe.audit.v1");
    let mut db = fixture.create(AuditStore::compiled(), [6; 16]).unwrap();
    let mut seed = Batch::new();
    seed.insert(&AuditEvent { id: 1 }).unwrap();
    db.commit(seed).unwrap();
    let mut merge = Batch::new();
    merge.delete::<AuditEvent>(1).unwrap();
    merge
        .insert(&history::User {
            id: 1,
            user_id: 44,
            event_id: Some(1),
            user_ids: vec![44, 45],
            items: vec![history::Item { user_id: 46 }],
        })
        .unwrap();
    db.commit(merge).unwrap();
    drop(db);
    let db = fixture.open(AuditStore::compiled()).unwrap();
    assert!(db.get::<AuditEvent>(1).unwrap().is_none());
    let receipt = db.get::<history::User>(1).unwrap().unwrap();
    assert_eq!(
        (
            receipt.user_id,
            receipt.event_id,
            receipt.user_ids,
            receipt.items[0].user_id
        ),
        (44, Some(1), vec![44, 45], 46)
    );
    assert!(history::User::SCHEMA.indexes.is_empty());
}
