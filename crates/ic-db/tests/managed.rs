//! Frozen IcyDB time-policy regressions on the single typed commit path.

pub mod support;

use crate::support::host as runtime;
use ic_db::design::prelude::*;
use ic_db::testing::raw_map::RawMap;
use ic_db::{Batch, Database, Error};
use ic_storage::{StableKey, VectorMemory};

///
/// CreatedAt
/// Gives `Timestamp` a distinct schema identity.
///

#[newtype(item(prim = "Timestamp"))]
struct CreatedAt {}

///
/// UpdatedAt
/// Gives `Timestamp` a distinct schema identity.
///

#[newtype(item(prim = "Timestamp"))]
struct UpdatedAt {}
type Changed = UpdatedAt;

///
/// Counter
/// Gives `Int64` a distinct schema identity.
///

#[newtype(item(prim = "Int64"))]
struct Counter {}

///
/// Entry
/// Exercises indexed access by `body` and `changed` on rows keyed by `id`.
///

#[entity(
    store = ic_db::testing::FixtureStore,
    pk(field = "id"),
    index(field = "body", unique),
    index(field = "changed"),
    fields(
        field(name = "id", value(item(prim = "Nat64"))),
        field(
            name = "body",
            value(item(prim = "Text", max_bytes = 32)),
            default = "ready"
        ),
        field(name = "born", value(item(is = "CreatedAt")), managed = "created_at"),
        field(
            name = "changed",
            value(item(is = "Changed", indirect)),
            managed = "updated_at"
        )
    )
)]
struct Entry {}

///
/// CreationOnly
/// Stores `value` and `created_at` under the `id` primary key.
///

#[entity(
    store = ic_db::testing::FixtureStore,
    pk(field = "id"),
    fields(
        field(name = "id", value(item(prim = "Nat64"))),
        field(name = "value", value(item(prim = "Nat64")), default = 0)
    ),
    timestamps(created_at)
)]
struct CreationOnly {}

///
/// UpdateOnly
/// Stores `value` and `updated_at` under the `id` primary key.
///

#[entity(
    store = ic_db::testing::FixtureStore,
    pk(field = "id"),
    fields(
        field(name = "id", value(item(prim = "Nat64"))),
        field(name = "value", value(item(prim = "Nat64")), default = 0)
    ),
    timestamps(updated_at)
)]
struct UpdateOnly {}

#[test]
fn independent_roles_share_batch_time_and_deletes_need_no_clock() {
    let backing = VectorMemory::default();
    let host = runtime(backing.clone());
    let schema = Schema::new(&[CreationOnly::SCHEMA, UpdateOnly::SCHEMA]).unwrap();
    for (name, expected, role) in [
        (
            "CreationOnly",
            "created_at",
            ic_db::ManagedTimestamp::CreatedAt,
        ),
        (
            "UpdateOnly",
            "updated_at",
            ic_db::ManagedTimestamp::UpdatedAt,
        ),
    ] {
        let description = schema.describe(Some(name)).unwrap();
        let fields = description.entities[0].fields;
        assert_eq!(fields.len(), 3);
        let managed: Vec<_> = fields
            .iter()
            .filter_map(|f| Some((f.name, f.managed?)))
            .collect();
        assert_eq!(managed, [(expected, role)]);
    }
    let mut db = Database::create(
        host.open_memory(&StableKey::parse("test.db.v1").unwrap())
            .unwrap(),
        schema,
        [1; 16],
    )
    .unwrap();
    let mut batch = Batch::at_for_test(time(-1));
    let mut created = batch.insert_input(CreationOnly::insert().id(1)).unwrap();
    let mut updated = batch.insert_input(UpdateOnly::insert().id(1)).unwrap();
    assert_eq!(created.created_at, time(-1));
    assert_eq!(updated.updated_at, time(-1));
    db.commit(batch).unwrap();
    created.value = 1;
    updated.value = 1;
    let mut batch = Batch::at_for_test(time(10));
    batch.replace(&created).unwrap();
    batch.replace(&updated).unwrap();
    let stored = db.commit_returning(batch, updated.id()).unwrap();
    assert_eq!(stored.value, updated.value);
    assert_eq!(stored.updated_at, time(10));
    assert_eq!(
        db.get::<CreationOnly>(1).unwrap().unwrap().created_at,
        time(-1)
    );
    assert_eq!(
        db.get::<UpdateOnly>(1).unwrap().unwrap().updated_at,
        time(10)
    );
    let before = backing.borrow().clone();
    let mut batch = Batch::at_for_test(time(20));
    batch.replace(&created).unwrap();
    batch.replace(&stored).unwrap();
    db.commit(batch).unwrap();
    assert_eq!(*backing.borrow(), before);
    let mut batch = Batch::new();
    batch.delete::<CreationOnly>(1).unwrap();
    batch.delete::<UpdateOnly>(1).unwrap();
    db.commit(batch).unwrap();
    assert!(db.get::<CreationOnly>(1).unwrap().is_none());
    assert!(db.get::<UpdateOnly>(1).unwrap().is_none());
}

fn time(n: i64) -> Timestamp {
    Timestamp::from_millis(n)
}

#[test]
fn one_batch_time_preserves_creation_and_updates_only_real_changes() {
    let backing = VectorMemory::default();
    let host = runtime(backing.clone());
    let mut db = Database::create(
        host.open_memory(&StableKey::parse("test.db.v1").unwrap())
            .unwrap(),
        Schema::new(&[Entry::SCHEMA]).unwrap(),
        [1; 16],
    )
    .unwrap();
    let mut automatic = Batch::new();
    let a = automatic.insert_input(Entry::insert().id(1)).unwrap();
    let b = automatic.insert_input(Entry::insert().id(2)).unwrap();
    assert_eq!(a.born, b.born);
    let mut batch = Batch::at_for_test(time(100));
    let first = batch.insert_input(Entry::insert().id(1)).unwrap();
    let second = batch
        .insert_input(Entry::insert().id(2).body("second".into()))
        .unwrap();
    assert_eq!(
        (
            first.born.0,
            first.changed.0,
            second.born.0,
            second.changed.0
        ),
        (time(100), time(100), time(100), time(100))
    );
    assert!(matches!(
        Batch::at_for_test(time(100)).insert(&first),
        Err(Error::ManagedField)
    ));
    db.commit(batch).unwrap();
    let mut updated = first;
    updated.body = "a longer replacement".into();
    let mut batch = Batch::at_for_test(time(200));
    batch.replace(&updated).unwrap();
    db.commit(batch).unwrap();
    let current = db.get::<Entry>(1).unwrap().unwrap();
    assert_eq!((current.born.0, current.changed.0), (time(100), time(200)));
    assert_eq!(
        db.index_prefix::<Entry>("changed", &[time(100).into()], 32)
            .unwrap(),
        vec![second]
    );
    assert_eq!(
        db.index_prefix::<Entry>("changed", &[time(200).into()], 32)
            .unwrap(),
        vec![current.clone()]
    );
    let before = backing.borrow().clone();
    for now in [0, 200, 300] {
        let mut batch = Batch::at_for_test(time(now));
        batch.replace(&current).unwrap();
        assert_eq!(db.commit_returning(batch, current.id()).unwrap(), current);
        assert_eq!(*backing.borrow(), before);
    }
    drop(db);
    let db = Database::open(
        host.open_memory(&StableKey::parse("test.db.v1").unwrap())
            .unwrap(),
        Schema::new(&[Entry::SCHEMA]).unwrap(),
    )
    .unwrap();
    assert_eq!(db.get::<Entry>(1).unwrap(), Some(current));
}

#[test]
fn upsert_assigns_managed_times_and_replays_the_original_request() {
    let backing = VectorMemory::default();
    let host = runtime(backing.clone());
    let mut db = Database::create(
        host.open_memory(&StableKey::parse("test.db.v1").unwrap())
            .unwrap(),
        Schema::new(&[Entry::SCHEMA]).unwrap(),
        [1; 16],
    )
    .unwrap();
    let mut request = Entry {
        id: 1,
        body: "pending".into(),
        born: CreatedAt(time(5)),
        changed: Box::new(UpdatedAt(time(6))),
    };
    for (now, body, updated, revision) in [
        (100, "pending", 100, 1),
        (200, "a longer nomination", 200, 2),
        (300, "a longer nomination", 200, 2),
    ] {
        let before = backing.borrow().clone();
        request.body = body.into();
        let mut batch = Batch::at_for_test(time(now));
        batch.upsert(&request).unwrap();
        let stored = db.commit_returning(batch, request.id()).unwrap();
        assert_eq!(
            (stored.born.0, stored.changed.0),
            (time(100), time(updated))
        );
        assert_eq!(stored.body, body);
        assert_eq!(db.get(request.id()).unwrap(), Some(stored.clone()));
        assert_eq!(
            db.index_prefix::<Entry>("changed", &[time(updated).into()], 32)
                .unwrap(),
            vec![stored]
        );
        assert_eq!(db.cardinality::<Entry>().unwrap(), 1);
        assert_eq!(db.revision::<Entry>().unwrap(), revision);
        if now == 300 {
            assert_eq!(*backing.borrow(), before);
        }
    }
    let before = backing.borrow().clone();
    request.body = "too early".into();
    let mut batch = Batch::at_for_test(time(199));
    batch.upsert(&request).unwrap();
    assert!(matches!(db.commit(batch), Err(Error::TimestampRegression)));
    assert_eq!(*backing.borrow(), before);

    // Two distinct primary keys cannot claim the same secondary unique value.
    let mut batch = Batch::at_for_test(time(400));
    batch.upsert(&request).unwrap();
    request.id = 2;
    batch.upsert(&request).unwrap();
    assert!(matches!(db.commit(batch), Err(Error::UniqueViolation)));
    assert_eq!(*backing.borrow(), before);
}

#[test]
fn single_row_session_writes_supply_managed_time_and_preserve_replays() {
    let host = runtime(VectorMemory::default());
    let db = Database::create(
        host.open_memory(&StableKey::parse("test.db.v1").unwrap())
            .unwrap(),
        Schema::new(&[Entry::SCHEMA]).unwrap(),
        [1; 16],
    )
    .unwrap();
    let db = ic_db::DatabaseSession::new(db);
    let mut seed = Batch::at_for_test(time(100));
    let mut old = seed.insert_input(Entry::insert().id(1)).unwrap();
    db.commit(seed).unwrap();

    let before = Timestamp::now();
    let inserted = db
        .insert_input(Entry::insert().id(2).body("reserved".into()))
        .unwrap();
    assert_eq!(db.get::<Entry>(2).unwrap(), Some(inserted.clone()));
    assert_eq!(inserted.born.0, inserted.changed.0);
    assert!((before..=Timestamp::now()).contains(&inserted.born.0));

    db.replace(&old).unwrap();
    assert_eq!(db.get::<Entry>(1).unwrap(), Some(old.clone()));
    old.body = "confirmed".into();
    db.replace(&old).unwrap();
    let confirmed = db.get::<Entry>(1).unwrap().unwrap();
    assert_eq!(confirmed.born.0, time(100));
    assert_eq!(confirmed.body, "confirmed");
    assert!((before..=Timestamp::now()).contains(&confirmed.changed.0));
}

#[test]
fn ownership_regression_and_constraint_refusals_leave_the_complete_batch_unchanged() {
    let backing = VectorMemory::default();
    let host = runtime(backing.clone());
    let mut db = Database::create(
        host.open_memory(&StableKey::parse("test.db.v1").unwrap())
            .unwrap(),
        Schema::new(&[Entry::SCHEMA]).unwrap(),
        [1; 16],
    )
    .unwrap();
    let mut batch = Batch::at_for_test(time(100));
    let row = batch.insert_input(Entry::insert().id(1)).unwrap();
    db.commit(batch).unwrap();
    let before = backing.borrow().clone();
    for mode in 0..4 {
        let mut candidate = row.clone();
        candidate.body = "changed".into();
        match mode {
            0 => candidate.born.0 = time(90),
            1 => candidate.changed.0 = time(101),
            _ => {}
        }
        let mut batch = Batch::at_for_test(time(if mode == 2 { 99 } else { 200 }));
        batch
            .insert_input(
                Entry::insert()
                    .id(2)
                    .body(if mode == 3 { "changed" } else { "other" }.into()),
            )
            .unwrap();
        batch.replace(&candidate).unwrap();
        let result = db.commit_returning(batch, candidate.id());
        match mode {
            0 | 1 => assert!(matches!(result, Err(Error::ManagedField))),
            2 => assert!(matches!(result, Err(Error::TimestampRegression))),
            3 => assert!(matches!(result, Err(Error::UniqueViolation))),
            _ => unreachable!(),
        }
        assert_eq!(*backing.borrow(), before);
    }
    for delete_selected in [false, true] {
        let mut batch = Batch::at_for_test(time(200));
        batch
            .insert_input(Entry::insert().id(2).body("other".into()))
            .unwrap();
        if delete_selected {
            batch.delete::<Entry>(1).unwrap();
        }
        assert!(matches!(
            db.commit_returning(batch, row.id()),
            Err(Error::Missing)
        ));
        assert_eq!(*backing.borrow(), before);
    }
    // Equal time is permitted for a real change; there is no hidden counter.
    let mut changed = row;
    changed.body = "equal time".into();
    let mut batch = Batch::at_for_test(time(100));
    batch.replace(&changed).unwrap();
    db.commit(batch).unwrap();
    assert_eq!(db.get::<Entry>(1).unwrap(), Some(changed));
}

#[test]
fn corrupt_managed_order_refuses_reads_and_noop_replacement_without_repair() {
    let backing = VectorMemory::default();
    let host = runtime(backing.clone());
    let memory = || {
        host.open_memory(&StableKey::parse("test.db.v1").unwrap())
            .unwrap()
    };
    let schema = || Schema::new(&[Entry::SCHEMA]).unwrap();
    let mut db = Database::create(memory(), schema(), [1; 16]).unwrap();
    let mut batch = Batch::at_for_test(time(100));
    let row = batch.insert_input(Entry::insert().id(1)).unwrap();
    db.commit(batch).unwrap();
    drop(db);
    let mut corrupt = row.encode().unwrap();
    // Independent framing: u32 text length, five UTF-8 bytes, then born/changed i64.
    corrupt[9..17].copy_from_slice(&101_i64.to_le_bytes());
    assert!(matches!(Entry::decode(&corrupt), Err(Error::Corrupt)));
    let mut map = RawMap::load(memory());
    let mut key = vec![2];
    key.extend(Entry::SCHEMA.id.to_be_bytes());
    key.extend(1_u64.to_be_bytes());
    map.insert(key, corrupt);
    drop(map);
    let before = backing.borrow().clone();
    let mut db = Database::open(memory(), schema()).unwrap();
    assert!(matches!(db.get::<Entry>(1), Err(Error::Corrupt)));
    let mut batch = Batch::at_for_test(time(200));
    batch.replace(&row).unwrap();
    assert!(matches!(db.commit(batch), Err(Error::Corrupt)));
    assert_eq!(*backing.borrow(), before);
}

#[test]
fn managed_policy_changes_identity_and_refuses_incompatible_reopen_intact() {
    let original = Schema::new(&[Entry::SCHEMA]).unwrap();
    let mut fields = Entry::SCHEMA.fields.to_vec();
    for field in &mut fields {
        field.managed = None;
    }
    let unowned = Box::leak(Box::new(ic_db::EntitySchema {
        fields: Box::leak(fields.into_boxed_slice()),
        ..*Entry::SCHEMA
    }));
    let different = Schema::new(&[unowned]).unwrap();
    assert_ne!(original.fingerprint(), different.fingerprint());
    let backing = VectorMemory::default();
    let host = runtime(backing.clone());
    drop(
        Database::create(
            host.open_memory(&StableKey::parse("test.db.v1").unwrap())
                .unwrap(),
            original,
            [1; 16],
        )
        .unwrap(),
    );
    let before = backing.borrow().clone();
    assert!(matches!(
        Database::open(
            host.open_memory(&StableKey::parse("test.db.v1").unwrap())
                .unwrap(),
            different
        ),
        Err(Error::IncompatibleSchema)
    ));
    assert_eq!(*backing.borrow(), before);
    for mode in 0..5 {
        let mut fields = Entry::SCHEMA.fields.to_vec();
        let born = fields.iter_mut().find(|f| f.name == "born").unwrap();
        match mode {
            0 => born.optional = true,
            1 => born.value = ic_db::FieldType::Int64,
            2 => born.default = Some(&ic_db::LiteralDefault::Int(0)),
            3 => born.managed = Some(ic_db::ManagedTimestamp::UpdatedAt),
            4 => {
                use ic_db::Value;
                born.value = ic_db::FieldType::Named(ic_db::TypeLink {
                    name: Counter::NAME,
                    definition: Counter::definition,
                });
            }
            _ => unreachable!(),
        }
        let invalid = Box::leak(Box::new(ic_db::EntitySchema {
            fields: Box::leak(fields.into_boxed_slice()),
            ..*Entry::SCHEMA
        }));
        assert!(matches!(Schema::new(&[invalid]), Err(Error::InvalidSchema)));
    }
}
