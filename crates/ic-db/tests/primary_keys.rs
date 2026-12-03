//! Supplied ULID keys retain typed identity through shared storage and references.

pub mod support;
use crate::support::fingerprint;
use crate::support::host;
use ic_db::design::prelude::*;
use ic_db::testing::raw_map::RawMap;
use ic_db::{Batch, Database, Error};
use ic_storage::{StableKey, VectorMemory};

///
/// KeyRow
/// Exercises references to `Numbered` on rows keyed by `id`.
///

#[entity(
    store = ic_db::testing::FixtureStore,
    pk(field = "id"),
    index(field = "value", unique),
    index(fields = ["owner", "id"]),
    fields(
        field(name = "id", value(item(prim = "Ulid"))),
        field(name = "owner", value(opt, item(prim = "Nat64")), references(entity = "Numbered")),
        field(name = "value", value(item(prim = "Nat64")))
    )
)]
pub(crate) struct KeyRow {}

///
/// Numbered
/// Exercises references to `KeyRow` on rows keyed by `id`.
///

#[entity(
    store = ic_db::testing::FixtureStore,
    pk(field = "id"),
    index(fields = ["target", "id"]),
    fields(
        field(name = "id", value(item(prim = "Nat64"))),
        field(name = "target", value(opt, item(prim = "Ulid")), references(entity = "KeyRow"))
    )
)]
pub(crate) struct Numbered {}

///
/// WrongReference
/// Exercises references to `KeyRow` on rows keyed by `id`.
///

#[entity(
    store = ic_db::testing::FixtureStore,
    pk(field = "id"),
    index(field = "target"),
    fields(
        field(name = "id", value(item(prim = "Nat64"))),
        field(
            name = "target",
            value(item(prim = "Nat64")),
            references(entity = "KeyRow")
        )
    )
)]
struct WrongReference {}

fn schema() -> Schema {
    Schema::new(&[KeyRow::SCHEMA, Numbered::SCHEMA]).unwrap()
}

fn rows() -> Vec<KeyRow> {
    [
        0,
        u64::MAX as u128,
        1_u128 << 64,
        (1_u128 << 80) - 1,
        1_u128 << 80,
        u128::MAX,
    ]
    .into_iter()
    .enumerate()
    .map(|(n, id)| KeyRow {
        id: Ulid::from_u128(id),
        owner: None,
        value: n as u64 + 1,
    })
    .collect()
}

#[test]
fn insert_input_issues_omitted_ulid_keys_and_preserves_explicit_ids() {
    let runtime = host(VectorMemory::default());
    let slot = StableKey::parse("test.db.v1").unwrap();
    let db = Database::create(runtime.open_memory(&slot).unwrap(), schema(), [12; 16]).unwrap();
    let session = ic_db::DatabaseSession::new(db);
    let mut batch = Batch::at_for_test(Timestamp::from_millis(123));
    let first = batch.insert_input(KeyRow::insert().value(1)).unwrap();
    let second = batch.insert_input(KeyRow::insert().value(2)).unwrap();
    assert_eq!(u128::from_be_bytes(first.id.to_bytes()) >> 80, 123);
    assert_eq!(
        u128::from_be_bytes(second.id.to_bytes()),
        u128::from_be_bytes(first.id.to_bytes()) + 1
    );
    session.commit(batch).unwrap();
    let auto = session.insert_input(KeyRow::insert().value(3)).unwrap();
    assert!(auto.id > second.id);
    let explicit = session
        .insert_input(KeyRow::insert().id(Ulid::MIN).value(4))
        .unwrap();
    assert_eq!(explicit.id, Ulid::MIN);
    for row in [first, second, auto, explicit] {
        assert_eq!(session.get::<KeyRow>(row.id).unwrap(), Some(row));
    }
    let mut invalid = Batch::at_for_test(Timestamp::from_millis(-1));
    assert!(matches!(
        invalid.insert_input(KeyRow::insert().value(5)),
        Err(Error::InvalidOperand)
    ));
}

fn physical_row(id: Ulid) -> Vec<u8> {
    let mut b = vec![2];
    b.extend(KeyRow::SCHEMA.id.to_be_bytes());
    b.extend(id.to_bytes());

    b
}

#[test]
fn typed_ids_keep_key_order_and_set_membership() {
    use std::collections::{BTreeSet, HashSet};

    let rows = rows();
    let first = rows[0].id();
    let last = rows[5].id();
    let inputs = [last, first, last];
    assert_eq!(
        BTreeSet::from(inputs).into_iter().collect::<Vec<_>>(),
        [first, last]
    );
    let seen = HashSet::from(inputs);
    assert_eq!(seen.len(), 2);
    assert!(seen.contains(&rows[5].id()));
}

#[test]
fn typed_keys_pages_unique_exchange_and_final_references() {
    assert!(matches!(
        Schema::new(&[WrongReference::SCHEMA, KeyRow::SCHEMA, Numbered::SCHEMA]),
        Err(Error::InvalidSchema)
    ));
    fingerprint::check(
        schema().fingerprint(),
        "31505849bb604252707f2d843050f1da9056aad564a60a83e82def73ad1d5a9a",
    );
    let backing = VectorMemory::default();
    let runtime = host(backing.clone());
    let slot = StableKey::parse("test.db.v1").unwrap();
    let mut db = Database::create(runtime.open_memory(&slot).unwrap(), schema(), [12; 16]).unwrap();
    let mut rows = rows();
    rows[0].owner = Some(1);
    let mut batch = Batch::new();
    for row in rows.iter().rev() {
        batch.insert(row).unwrap();
    }
    batch
        .insert(&Numbered {
            id: 1,
            target: Some(Ulid::MIN),
        })
        .unwrap();
    batch
        .insert(&Numbered {
            id: 2,
            target: None,
        })
        .unwrap();
    db.commit(batch).unwrap();
    assert_eq!(db.get::<KeyRow>(Ulid::MIN).unwrap(), Some(rows[0].clone()));
    assert_eq!(db.get::<KeyRow>(Ulid::MAX).unwrap(), Some(rows[5].clone()));
    let ids = [rows[0].id(), rows[5].id()];
    let matches = db
        .query::<KeyRow>()
        .filter_in(KeyRow::ID, &ids)
        .fetch()
        .unwrap();
    assert_eq!(matches.rows, [rows[0].clone(), rows[5].clone()]);
    let references = db
        .query::<Numbered>()
        .eq(Numbered::TARGET, ids.first().unwrap())
        .fetch()
        .unwrap();
    assert_eq!(references.rows.len(), 1);
    assert_eq!(references.rows[0].id, 1);
    assert!(matches!(
        db.query::<Numbered>().eq(Numbered::ID, ids[0]).fetch(),
        Err(Error::InvalidOperand)
    ));
    let first = db.page::<KeyRow>(None, 3).unwrap();
    assert_eq!(first.rows, rows[..3]);
    assert_eq!(first.next_after, Some(rows[2].id));
    let next = db.page::<KeyRow>(first.next_after, 3).unwrap();
    assert_eq!(next.rows, rows[3..]);
    assert_eq!(next.next_after, None);
    assert!(
        db.page::<KeyRow>(Some(Ulid::MAX), 3)
            .unwrap()
            .rows
            .is_empty()
    );
    assert_eq!(
        db.index_prefix::<KeyRow>("value", &[6_u64.into()], 1)
            .unwrap(),
        vec![rows[5].clone()]
    );
    assert_eq!(
        db.index_prefix::<KeyRow>("owner,id", &[ic_db::IndexValue::Absent], 32)
            .unwrap(),
        rows[1..]
    );
    assert_eq!(
        db.index_prefix::<Numbered>("target,id", &[Ulid::MIN.into()], 32)
            .unwrap()[0]
            .id,
        1
    );
    let before = backing.borrow().clone();
    let mut b = Batch::new();
    b.replace(&rows[0]).unwrap();
    db.commit(b).unwrap();
    assert_eq!(*backing.borrow(), before);
    let mut b = Batch::new();
    b.delete::<KeyRow>(Ulid::MIN).unwrap();
    assert!(matches!(db.commit(b), Err(Error::ReferenceViolation)));
    assert_eq!(*backing.borrow(), before);
    let mut b = Batch::new();
    b.insert(&Numbered {
        id: 3,
        target: Some(Ulid::from_u128(7)),
    })
    .unwrap();
    assert!(matches!(db.commit(b), Err(Error::ReferenceViolation)));
    assert_eq!(*backing.borrow(), before);
    let mut b = Batch::new();
    b.delete::<Numbered>(1).unwrap();
    assert!(matches!(db.commit(b), Err(Error::ReferenceViolation)));
    assert_eq!(*backing.borrow(), before);
    let mut duplicate = rows[0].clone();
    duplicate.value = rows[5].value;
    let mut b = Batch::new();
    b.replace(&duplicate).unwrap();
    assert!(matches!(db.commit(b), Err(Error::UniqueViolation)));
    assert_eq!(*backing.borrow(), before);
    let mut b = Batch::new();
    b.replace(&rows[0]).unwrap();
    b.delete::<KeyRow>(Ulid::MIN).unwrap();
    assert!(matches!(db.commit(b), Err(Error::DuplicateTarget)));
    assert_eq!(*backing.borrow(), before);
    rows[0].value = 6;
    rows[5].value = 1;
    let mut b = Batch::new();
    b.replace(&rows[5]).unwrap();
    b.replace(&rows[0]).unwrap();
    db.commit(b).unwrap();
    drop(db);
    let mut db = Database::open(runtime.open_memory(&slot).unwrap(), schema()).unwrap();
    assert_eq!(db.page::<KeyRow>(None, 32).unwrap().rows, rows);
    assert_eq!(
        db.index_prefix::<KeyRow>("value", &[1_u64.into()], 1)
            .unwrap()[0]
            .id,
        Ulid::MAX
    );
    // Delete/repoint against the complete final state, including the mixed-key cycle.
    let mut b = Batch::new();
    b.delete::<KeyRow>(Ulid::MIN).unwrap();
    b.delete::<Numbered>(1).unwrap();
    db.commit(b).unwrap();
    assert!(db.get::<KeyRow>(Ulid::MIN).unwrap().is_none());
    assert_eq!(db.revision::<KeyRow>().unwrap(), 3);
    // An absent reference does not point to the all-zero ULID.
    assert!(db.get::<Numbered>(2).unwrap().unwrap().target.is_none());
}

#[test]
fn physical_bytes_and_wrong_owner_refuse_without_mutation() {
    let backing = VectorMemory::default();
    let runtime = host(backing.clone());
    let slot = StableKey::parse("test.db.v1").unwrap();
    let mut db = Database::create(runtime.open_memory(&slot).unwrap(), schema(), [12; 16]).unwrap();
    let row = rows().pop().unwrap();
    let mut b = Batch::new();
    b.insert(&row).unwrap();
    db.commit(b).unwrap();
    drop(db);
    let raw = RawMap::load(runtime.open_memory(&slot).unwrap());
    let mut expected = vec![255; 16];
    expected.push(0);
    expected.extend(6_u64.to_le_bytes());
    assert_eq!(raw.get(&physical_row(Ulid::MAX)).unwrap(), expected);
    let unique = KeyRow::SCHEMA
        .indexes
        .iter()
        .find(|i| i.name == "value")
        .unwrap();
    let mut index = vec![3];
    index.extend(KeyRow::SCHEMA.id.to_be_bytes());
    index.extend(unique.id.to_be_bytes());
    index.extend(6_u64.to_be_bytes());
    assert_eq!(raw.get(&index).unwrap(), vec![255; 16]);
    let nonunique = KeyRow::SCHEMA
        .indexes
        .iter()
        .find(|i| i.name == "owner,id")
        .unwrap();
    let mut full = vec![3];
    full.extend(KeyRow::SCHEMA.id.to_be_bytes());
    full.extend(nonunique.id.to_be_bytes());
    full.push(0);
    full.extend([255; 16]);
    full.extend([255; 16]);
    assert_eq!(raw.get(&full).unwrap(), vec![255; 16]);
    drop(raw);
    for owner in [vec![255; 15], vec![255; 17], vec![0; 16]] {
        let mut raw = RawMap::load(runtime.open_memory(&slot).unwrap());
        raw.insert(index.clone(), owner);
        drop(raw);
        let mut db = Database::open(runtime.open_memory(&slot).unwrap(), schema()).unwrap();
        let before = backing.borrow().clone();
        assert!(matches!(
            db.index_prefix::<KeyRow>("value", &[6_u64.into()], 1),
            Err(Error::Corrupt)
        ));
        let mut b = Batch::new();
        b.delete::<KeyRow>(Ulid::MAX).unwrap();
        assert!(matches!(db.commit(b), Err(Error::Corrupt)));
        let session = ic_db::DatabaseSession::new(db);
        assert!(matches!(
            session.insert_if_absent::<KeyRowByValue>(
                KeyRow::insert().id(Ulid::from_u128(4)).value(6)
            ),
            Err(Error::Corrupt)
        ));
        assert_eq!(*backing.borrow(), before);
        drop(session);
    }
    let mut raw = RawMap::load(runtime.open_memory(&slot).unwrap());
    raw.insert(index, vec![255; 16]);
    raw.remove(&physical_row(Ulid::MAX));
    drop(raw);
    let original = physical_row(Ulid::MAX);
    let mut wrong_id = expected.clone();
    wrong_id[0] = 0;
    let mut truncated_payload = expected.clone();
    truncated_payload.pop();
    for invalid in [wrong_id, truncated_payload] {
        let mut raw = RawMap::load(runtime.open_memory(&slot).unwrap());
        raw.insert(original.clone(), invalid);
        drop(raw);
        let db = Database::open(runtime.open_memory(&slot).unwrap(), schema()).unwrap();
        let before = backing.borrow().clone();
        let ids = db
            .query::<KeyRow>()
            .filter_ulid_time(KeyRow::ID, Ulid::MAX.timestamp()..Timestamp::MAX)
            .select(|row| row.id)
            .fetch();
        assert!(matches!(ids, Err(Error::Corrupt)));
        assert_eq!(*backing.borrow(), before);
        drop(db);
        let mut raw = RawMap::load(runtime.open_memory(&slot).unwrap());
        raw.remove(&original);
    }

    let mut trailing = original.clone();
    trailing.push(0);
    for bad in [original[..20].to_vec(), trailing, physical_row(Ulid::MIN)] {
        let mut raw = RawMap::load(runtime.open_memory(&slot).unwrap());
        raw.insert(bad.clone(), expected.clone());
        drop(raw);
        let db = Database::open(runtime.open_memory(&slot).unwrap(), schema()).unwrap();
        assert!(matches!(db.page::<KeyRow>(None, 32), Err(Error::Corrupt)));
        drop(db);
        let mut raw = RawMap::load(runtime.open_memory(&slot).unwrap());
        raw.remove(&bad);
    }
}

///
/// NumericIdentity
/// Exercises an alternate `Identity` declaration under the same logical identity.
///

#[entity(
    store = ic_db::testing::FixtureStore,
    name = "Identity",
    pk(field = "id"),
    fields(field(name = "id", value(item(prim = "Nat64"))))
)]
struct NumericIdentity {}

///
/// UlidIdentity
/// Exercises an alternate `Identity` declaration under the same logical identity.
///

#[entity(
    store = ic_db::testing::FixtureStore,
    name = "Identity",
    pk(field = "id"),
    fields(field(name = "id", value(item(prim = "Ulid"))))
)]
struct UlidIdentity {}
#[test]
fn changing_primary_type_refuses_existing_data_intact() {
    let backing = VectorMemory::default();
    let runtime = host(backing.clone());
    let slot = StableKey::parse("test.db.v1").unwrap();
    let old = || Schema::new(&[NumericIdentity::SCHEMA]).unwrap();
    let mut db = Database::create(runtime.open_memory(&slot).unwrap(), old(), [12; 16]).unwrap();
    let mut b = Batch::new();
    b.insert(&NumericIdentity { id: u64::MAX }).unwrap();
    db.commit(b).unwrap();
    drop(db);
    let before = backing.borrow().clone();
    assert!(matches!(
        Database::open(
            runtime.open_memory(&slot).unwrap(),
            Schema::new(&[UlidIdentity::SCHEMA]).unwrap()
        ),
        Err(Error::IncompatibleSchema)
    ));
    assert_eq!(*backing.borrow(), before);
    let db = Database::open(runtime.open_memory(&slot).unwrap(), old()).unwrap();
    assert_eq!(
        db.get::<NumericIdentity>(u64::MAX).unwrap(),
        Some(NumericIdentity { id: u64::MAX })
    );
}

#[test]
fn embedded_time_bounds_seek_the_ulid_primary_key() {
    let fixture = ic_db::testing::Fixture::new("test.ulid.v1");
    let mut db = fixture.create(schema(), [1; 16]).unwrap();
    let rows = rows();
    let mut batch = Batch::new();
    for row in &rows {
        batch.insert(row).unwrap();
    }
    db.commit(batch).unwrap();
    let all = db
        .query::<KeyRow>()
        .filter_ulid_time(KeyRow::ID, Timestamp::MIN..Timestamp::MAX)
        .work_limit(1)
        .count()
        .unwrap();
    assert_eq!((all.value, all.examined, all.fetched), (6, 0, 0));
    let ts = Timestamp::from_millis;
    for (start, end, expected) in [
        (-10, 1, &rows[..4]),
        (1, 2, &rows[4..5]),
        ((1_i64 << 48) - 1, i64::MAX, &rows[5..]),
        (i64::MIN, 0, &rows[..0]),
        (1_i64 << 48, i64::MAX, &rows[..0]),
        (2, 1, &rows[..0]),
        (0, 0, &rows[..0]),
    ] {
        let page = db
            .query::<KeyRow>()
            .filter_ulid_time(KeyRow::ID, ts(start)..ts(end))
            .fetch()
            .unwrap();
        assert_eq!(page.rows, expected);
        assert_eq!(page.examined, expected.len());
    }
    assert!(matches!(
        db.query::<KeyRow>()
            .filter_ulid_time(KeyRow::VALUE, ts(-1)..ts(0))
            .count(),
        Err(Error::InvalidOperand)
    ));

    let day = rows[4].id.timestamp().utc_date().unwrap();
    let window = day.utc_timestamp_range();
    let expected: Vec<_> = rows[..5].iter().rev().map(|row| row.id).collect();
    drop(db);
    let mut cursor = None;
    for (page_number, ids) in expected.chunks(2).enumerate() {
        let db = fixture.open(schema()).unwrap();
        let listing = |range| {
            db.query::<KeyRow>()
                .filter_ulid_time(KeyRow::ID, range)
                .order_desc(KeyRow::ID)
                .limit(2)
        };
        if let Some(after) = &cursor {
            // Changing the included milliseconds changes the query even if the
            // cursor's last ID still lies within the new interval.
            assert!(matches!(
                listing(ts(0)..ts(2)).after(after).fetch(),
                Err(Error::InvalidCursor)
            ));
            assert!(matches!(
                db.query::<KeyRow>()
                    .filter_ulid_time(KeyRow::ID, window.clone())
                    .order_asc(KeyRow::ID)
                    .limit(2)
                    .after(after)
                    .fetch(),
                Err(Error::InvalidCursor)
            ));
        }
        let page = listing(window.clone())
            .after(cursor.as_ref())
            .fetch()
            .unwrap();
        assert_eq!(page.rows.iter().map(|row| row.id).collect::<Vec<_>>(), ids);
        assert_eq!(page.examined, ids.len());
        cursor = page
            .next
            .map(|c| ic_db::QueryCursor::from_bytes(&c.to_bytes()).unwrap());
        assert_eq!(cursor.is_some(), (page_number + 1) * 2 < expected.len());
    }
}

#[entity(store = ic_db::testing::FixtureStore, pk(field = "id"),
    fields(field(name = "id", value(item(prim = "Principal")))))]
struct Wallet {}

#[entity(store = ic_db::testing::FixtureStore, pk(fields = ["wallet", "project"]),
    index(field = "wallet"), index(field = "rank"),
    fields(field(name = "rank", value(item(prim = "Nat8"))),
           field(name = "project", value(item(prim = "Principal"))),
           field(name = "wallet", value(item(prim = "Principal")), references(entity = "Wallet"))))]
struct Membership {}

#[entity(store = ic_db::testing::FixtureStore, pk(fields = ["ledger", "account"]),
    index(fields = ["owner", "project"], references(entity = "Membership")),
    fields(field(name = "account", value(item(prim = "Account"))),
           field(name = "ledger", value(item(prim = "Ulid"))),
           field(name = "owner", value(item(prim = "Principal"))),
           field(name = "project", value(item(prim = "Principal")))))]
struct Balance {}

#[test]
fn composite_identity_orders_pages_and_enforces_whole_references_in_final_batch_state() {
    let schema = || Schema::new(&[Wallet::SCHEMA, Membership::SCHEMA, Balance::SCHEMA]).unwrap();
    let runtime = host(VectorMemory::default());
    let slot = StableKey::parse("test.db.v1").unwrap();
    let db = Database::create(runtime.open_memory(&slot).unwrap(), schema(), [4; 16]).unwrap();
    let session = ic_db::DatabaseSession::new(db);
    let wallet = Principal::from_slice(&[4]);
    let key = |peer| MembershipKey {
        wallet,
        project: Principal::from_slice(&[peer]),
    };
    let row = |peer| Membership {
        wallet,
        project: key(peer).project,
        rank: 1,
    };
    assert!(matches!(
        session.insert(&row(0)),
        Err(Error::ReferenceViolation)
    ));
    session.insert(&Wallet { id: wallet }).unwrap();
    for peer in [8, 1, 4] {
        session.insert(&row(peer)).unwrap();
    }
    assert!(matches!(session.insert(&row(1)), Err(Error::Exists)));
    assert_eq!(session.get::<Membership>(key(1)).unwrap(), Some(row(1)));
    assert_eq!(session.get::<Membership>(key(2)).unwrap(), None);
    assert_eq!(
        session
            .get_many::<Membership>(&[key(1), key(2), key(8)])
            .select(|cols| cols.project)
            .fetch()
            .unwrap(),
        [Some(key(1).project), None, Some(key(8).project)]
    );
    let browse = |parts: &[ic_db::IndexValue<'_>]| {
        session.read()?.browse_page(
            &[ic_db::BrowseEntity {
                entity: "Membership",
                fields: &["project", "wallet"],
            }],
            "Membership",
            ic_db::BrowseFrom::Key(parts),
            1,
            64,
        )
    };
    let target = key(4);
    let exact = browse(&[wallet.into(), target.project.into()]).unwrap();
    assert!(exact.next.is_none());
    assert_eq!(
        exact.rows().next().unwrap().unwrap(),
        [
            ic_db::BrowseValue::Scalar(target.project.into()),
            ic_db::BrowseValue::Scalar(wallet.into())
        ]
    );
    assert_eq!(
        browse(&[wallet.into(), key(2).project.into()])
            .unwrap()
            .rows()
            .len(),
        0
    );
    assert!(matches!(
        browse(&[wallet.into()]),
        Err(Error::InvalidOperand)
    ));
    let page = || {
        session
            .query::<Membership>()
            .eq("wallet", wallet)
            .order_asc("project")
            .limit(2)
    };
    let first = page().fetch().unwrap();
    assert_eq!(first.rows, [row(1), row(4)]);
    assert_eq!(
        page()
            .after(Some(&first.next.unwrap()))
            .fetch()
            .unwrap()
            .rows,
        [row(8)]
    );
    assert_eq!(
        session
            .query::<Membership>()
            .by_id(key(4))
            .work_limit(1)
            .fetch()
            .unwrap()
            .rows,
        [row(4)]
    );
    let ranked = || {
        session
            .query::<Membership>()
            .using_index("rank", &[1u8.into()])
            .limit(2)
    };
    let first = ranked().fetch().unwrap();
    assert_eq!(first.rows, [row(1), row(4)]);
    assert_eq!(
        ranked().after(first.next.as_ref()).fetch().unwrap().rows,
        [row(8)]
    );
    let balance = Balance {
        ledger: Ulid::MAX,
        account: Account {
            owner: wallet,
            subaccount: Some([0xff; 32]),
        },
        owner: wallet,
        project: key(4).project,
    };
    session.insert(&balance).unwrap();
    assert!(matches!(
        session.delete::<Membership>(key(4)),
        Err(Error::ReferenceViolation)
    ));
    assert!(matches!(
        session.delete::<Wallet>(wallet),
        Err(Error::ReferenceViolation)
    ));
    let mut batch = Batch::new();
    batch.delete::<Membership>(key(4)).unwrap();
    let mut changed = balance.clone();
    changed.project = key(7).project;
    batch.replace(&changed).unwrap();
    assert!(matches!(
        session.commit(batch),
        Err(Error::ReferenceViolation)
    ));
    assert_eq!(
        session.get::<Balance>(balance.key()).unwrap(),
        Some(balance.clone())
    );
    let mut batch = Batch::new();
    batch.delete::<Membership>(key(4)).unwrap();
    batch.replace(&changed).unwrap();
    batch.insert(&row(7)).unwrap();
    session.commit(batch).unwrap();
    drop(session);
    let db = Database::open(runtime.open_memory(&slot).unwrap(), schema()).unwrap();
    assert_eq!(db.get::<Balance>(balance.key()).unwrap(), Some(changed));
    assert_eq!(db.get::<Membership>(key(4)).unwrap(), None);
    assert_eq!(
        db.page::<Membership>(Some(key(1)), 2).unwrap().rows,
        [row(7), row(8)]
    );
}

#[test]
fn component_order_binds_the_manifest_and_invalid_pairs_refuse_at_admission() {
    fn schema(keys: &'static [&'static str], use_secondary: bool) -> Result<Schema, Error> {
        let mut fields = Membership::SCHEMA.fields.to_vec();
        let wallet = fields
            .iter_mut()
            .find(|field| field.name == "wallet")
            .unwrap();
        let lookup = Membership::SCHEMA
            .indexes
            .iter()
            .find(|index| index.name == "wallet")
            .unwrap();
        wallet.reference.as_mut().unwrap().index = use_secondary.then_some(lookup.id);
        let membership = Box::leak(Box::new(ic_db::EntitySchema {
            fields: fields.leak(),
            primary_key: keys,
            ..*Membership::SCHEMA
        }));
        Schema::new(&[Wallet::SCHEMA, membership])
    }
    for keys in [
        &[][..],
        &["wallet", "wallet"],
        &["wallet", "absent"],
        &["wallet", "project", "rank", "project"],
    ] {
        assert!(matches!(schema(keys, false), Err(Error::InvalidSchema)));
    }
    assert!(matches!(
        schema(&["wallet", "project"], true),
        Err(Error::InvalidSchema)
    ));
    assert!(matches!(
        schema(&["project", "wallet"], false),
        Err(Error::InvalidSchema)
    ));
    let original = || schema(&["wallet", "project"], false).unwrap();
    let swapped = || schema(&["project", "wallet"], true).unwrap();
    assert_ne!(original().fingerprint(), swapped().fingerprint());
    let runtime = host(VectorMemory::default());
    let slot = StableKey::parse("test.db.v1").unwrap();
    drop(Database::create(runtime.open_memory(&slot).unwrap(), original(), [8; 16]).unwrap());
    assert!(matches!(
        Database::open(runtime.open_memory(&slot).unwrap(), swapped()),
        Err(Error::IncompatibleSchema)
    ));
    Database::open(runtime.open_memory(&slot).unwrap(), original()).unwrap();
}

#[test]
fn composite_owner_suffix_and_cursor_use_the_same_complete_physical_identity() {
    let schemas = || Schema::new(&[Wallet::SCHEMA, Membership::SCHEMA]).unwrap();
    let runtime = host(VectorMemory::default());
    let slot = StableKey::parse("test.db.v1").unwrap();
    let mut db = Database::create(runtime.open_memory(&slot).unwrap(), schemas(), [8; 16]).unwrap();
    let wallet = Principal::from_slice(&[255; 29]);
    let mut batch = Batch::new();
    batch.insert(&Wallet { id: wallet }).unwrap();
    for project in [
        Principal::from_slice(&[]),
        Principal::from_slice(&[255; 29]),
    ] {
        batch
            .insert(&Membership {
                wallet,
                project,
                rank: 3,
            })
            .unwrap();
    }
    db.commit(batch).unwrap();
    let query = || {
        db.query::<Membership>()
            .using_index("rank", &[3u8.into()])
            .limit(1)
    };
    let page = query().keys().unwrap();
    assert_eq!(page.fetched, 0);
    assert_eq!(page.rows[0].wallet, wallet);
    assert_eq!(page.rows[0].project, Principal::from_slice(&[]));
    let next = query().after(page.next.as_ref()).keys().unwrap();
    assert_eq!(next.rows[0].project, Principal::from_slice(&[255; 29]));
    let cursor = query().fetch().unwrap().next.unwrap().to_bytes();
    let index = Membership::SCHEMA
        .indexes
        .iter()
        .find(|i| i.name == "rank")
        .unwrap();
    let mut physical = vec![3];
    physical.extend(Membership::SCHEMA.id.to_be_bytes());
    physical.extend(index.id.to_be_bytes());
    physical.push(3);
    let mut owner = vec![29];
    owner.extend([255; 29]);
    owner.push(0);
    physical.extend(&owner);
    assert_eq!(&cursor[34..], physical);
    for invalid in [
        &cursor[..cursor.len() - 1],
        &[&cursor[..], &[0]].concat()[..],
    ] {
        let cursor = ic_db::QueryCursor::from_bytes(invalid).unwrap();
        assert!(matches!(
            query().after(&cursor).fetch(),
            Err(Error::InvalidCursor)
        ));
    }
    drop(db);
    let raw = RawMap::load(runtime.open_memory(&slot).unwrap());
    assert_eq!(raw.get(&physical).unwrap(), owner);
}

#[entity(store = ic_db::testing::FixtureStore, pk(fields = ["wallet_id", "page"]),
    fields(field(name = "wallet_id", value(item(prim = "Principal")), references(entity = "Wallet")),
           field(name = "page", value(item(prim = "Nat32")))))]
struct WalletPage {}

#[test]
fn primary_reverse_prefix_distinguishes_adjacent_parents_and_surviving_pages() {
    let schema = || Schema::new(&[Wallet::SCHEMA, WalletPage::SCHEMA]).unwrap();
    let runtime = host(VectorMemory::default());
    let slot = StableKey::parse("test.db.v1").unwrap();
    let mut db = Database::create(runtime.open_memory(&slot).unwrap(), schema(), [4; 16]).unwrap();
    let first = Principal::from_slice(&[7]);
    let adjacent = Principal::from_slice(&[7, 0]);
    let mut seed = Batch::new();
    seed.insert(&Wallet { id: first }).unwrap();
    seed.insert(&Wallet { id: adjacent }).unwrap();
    for wallet_id in [first, adjacent] {
        seed.insert_input(WalletPage::insert().wallet_id(wallet_id).page(1))
            .unwrap();
    }
    db.commit(seed).unwrap();
    drop(db);
    let mut db = Database::open(runtime.open_memory(&slot).unwrap(), schema()).unwrap();
    let mut replaced = Batch::new();
    replaced.delete::<Wallet>(first).unwrap();
    replaced
        .replace(&WalletPage {
            wallet_id: first,
            page: 1,
        })
        .unwrap();
    assert!(matches!(
        db.commit(replaced),
        Err(Error::ReferenceViolation)
    ));

    let mut extra = Batch::new();
    extra
        .insert_input(WalletPage::insert().wallet_id(first).page(2))
        .unwrap();
    db.commit(extra).unwrap();
    let mut remove = Batch::new();
    assert!(matches!(
        db.stage_delete_page::<WalletPage>(&mut remove, WalletPage::WALLET_ID, 1_u32, 1),
        Err(Error::InvalidOperand)
    ));
    let page = db
        .stage_delete_page::<WalletPage>(&mut remove, WalletPage::WALLET_ID, first, 1)
        .unwrap();
    assert_eq!((page.staged, page.exhausted), (1, false));
    db.commit(remove).unwrap();
    let mut remove = Batch::new();
    let page = db
        .stage_delete_page::<WalletPage>(&mut remove, WalletPage::WALLET_ID, first, 1)
        .unwrap();
    assert_eq!((page.staged, page.exhausted), (1, true));
    remove.delete::<Wallet>(first).unwrap();
    db.commit(remove).unwrap();
    assert!(
        db.get::<WalletPage>(WalletPageKey {
            wallet_id: adjacent,
            page: 1
        })
        .unwrap()
        .is_some()
    );
}

#[entity(
    store = ic_db::testing::FixtureStore,
    pk(fields = ["tenant", "group_id", "bucket"]),
    fields(
        field(name = "tenant", value(item(prim = "Nat32"))),
        field(name = "group_id", value(item(prim = "Nat16"))),
        field(name = "bucket", value(item(prim = "Nat8")))
    )
)]
struct Bucket {}

#[entity(
    store = ic_db::testing::FixtureStore,
    pk(fields = ["tenant", "group_id", "bucket", "part"]),
    index(fields = ["tenant", "group_id", "bucket"], references(entity = "Bucket")),
    fields(
        field(name = "tenant", value(item(prim = "Nat32"))),
        field(name = "group_id", value(item(prim = "Nat16"))),
        field(name = "bucket", value(item(prim = "Nat8"))),
        field(name = "part", value(item(prim = "Nat64")))
    )
)]
struct Part {}

#[entity(
    store = ic_db::testing::FixtureStore,
    pk(field = "id"),
    index(fields = ["tenant", "group_id", "bucket", "part"], references(entity = "Part")),
    fields(
        field(name = "id", value(item(prim = "Nat64"))),
        field(name = "tenant", value(item(prim = "Nat32"))),
        field(name = "group_id", value(item(prim = "Nat16"))),
        field(name = "bucket", value(item(prim = "Nat8"))),
        field(name = "part", value(item(prim = "Nat64")))
    )
)]
struct PartReceipt {}

#[test]
fn compound_reference_requires_the_entire_ordered_target_key() {
    for primary_key in [
        &["tenant", "group_id", "bucket"][..],
        &["tenant", "group_id", "part", "bucket"],
    ] {
        let target = Box::leak(Box::new(ic_db::EntitySchema {
            primary_key,
            ..*Part::SCHEMA
        }));
        assert!(matches!(
            Schema::new(&[Bucket::SCHEMA, target, PartReceipt::SCHEMA]),
            Err(Error::InvalidSchema)
        ));
    }
}

#[test]
fn wide_identity_seeks_contiguous_prefixes_and_preserves_complete_references() {
    let runtime = host(VectorMemory::default());
    let slot = StableKey::parse("test.db.v1").unwrap();
    let schema = || Schema::new(&[Bucket::SCHEMA, Part::SCHEMA, PartReceipt::SCHEMA]).unwrap();
    let mut db = Database::create(runtime.open_memory(&slot).unwrap(), schema(), [7; 16]).unwrap();
    let mut batch = Batch::new();
    for tenant in 0..2 {
        for group_id in 0..2 {
            for bucket in 0..2 {
                batch
                    .insert(&Bucket {
                        tenant,
                        group_id,
                        bucket,
                    })
                    .unwrap();
                for part in 0..2 {
                    batch
                        .insert(&Part {
                            tenant,
                            group_id,
                            bucket,
                            part,
                        })
                        .unwrap();
                }
            }
        }
    }
    db.commit(batch).unwrap();
    let key = PartKey {
        tenant: 1,
        group_id: 1,
        bucket: 1,
        part: 0,
    };
    let receipt = PartReceipt {
        id: 42,
        tenant: 1,
        group_id: 1,
        bucket: 1,
        part: 0,
    };
    let mut batch = Batch::new();
    batch.insert(&receipt).unwrap();
    db.commit(batch).unwrap();
    assert_eq!(
        db.query::<Part>()
            .by_id(key)
            .work_limit(1)
            .first()
            .unwrap()
            .unwrap()
            .key(),
        key
    );
    assert_eq!(db.get::<Part>(key).unwrap().unwrap().key(), key);
    let parent = BucketKey {
        tenant: 1,
        group_id: 1,
        bucket: 1,
    };
    let mut batch = Batch::new();
    batch.delete::<Bucket>(parent).unwrap();
    assert!(matches!(db.commit(batch), Err(Error::ReferenceViolation)));
    let mut batch = Batch::new();
    batch.delete::<Part>(key).unwrap();
    assert!(matches!(db.commit(batch), Err(Error::ReferenceViolation)));
    for depth in 1..=3 {
        let mut q = db.query::<Part>().eq(Part::TENANT, 1_u32);
        if depth >= 2 {
            q = q.eq(Part::GROUP_ID, 1_u16);
        }
        if depth >= 3 {
            q = q.eq(Part::BUCKET, 1_u8);
        }
        let expected = 1 << (4 - depth);
        let page = q.fetch().unwrap();
        assert_eq!((page.rows.len(), page.examined), (expected, expected));
    }
    let count = db
        .query::<Part>()
        .eq(Part::TENANT, 1_u32)
        .eq(Part::GROUP_ID, 0_u16)
        .count()
        .unwrap();
    assert_eq!((count.value, count.examined, count.fetched), (4, 4, 0));
    let q = || {
        db.query::<Part>()
            .eq(Part::BUCKET, 1_u8)
            .eq(Part::TENANT, 1_u32)
            .eq(Part::GROUP_ID, 1_u16)
            .order_desc(Part::PART)
            .limit(1)
    };
    #[cfg(feature = "explain")]
    {
        let plan = q().explain().unwrap();
        assert_eq!(plan.index, None);
        assert_eq!(
            plan.equality_prefix
                .iter()
                .map(|(f, _)| *f)
                .collect::<Vec<_>>(),
            Part::SCHEMA.primary_key[..3]
        );
        assert!(plan.residual.is_empty());
    }
    let page = q().fetch().unwrap();
    assert_eq!(page.rows[0].part, 1);
    let cursor = page.next.unwrap().to_bytes();
    drop(db);
    let db = Database::open(runtime.open_memory(&slot).unwrap(), schema()).unwrap();
    let cursor = ic_db::QueryCursor::from_bytes(&cursor).unwrap();
    let last = db
        .query::<Part>()
        .eq(Part::BUCKET, 1_u8)
        .eq(Part::TENANT, 1_u32)
        .eq(Part::GROUP_ID, 1_u16)
        .order_desc(Part::PART)
        .after(&cursor)
        .fetch()
        .unwrap();
    assert_eq!(last.rows[0].key(), key);
    assert_eq!(last.examined, 1);
    assert!(last.next.is_none());
    // Leaving a hole in the primary prefix must still return both groups.
    assert_eq!(
        db.query::<Part>()
            .eq(Part::TENANT, 1_u32)
            .eq(Part::BUCKET, 1_u8)
            .fetch()
            .unwrap()
            .rows
            .len(),
        4
    );
    assert_eq!(
        db.index_prefix::<PartReceipt>(
            "tenant,group_id,bucket,part",
            &[1_u32.into(), 1_u16.into(), 1_u8.into(), 0_u64.into()],
            1
        )
        .unwrap(),
        [receipt]
    );
}

#[entity(
    store = ic_db::testing::FixtureStore,
    pk(field = "id"),
    fields(field(name = "id", value(item(prim = "Ulid"))))
)]
struct Collection {}

#[enum_(variant(name = "Transfer"), variant(name = "Mint"))]
struct ActivityKind {}

#[enum_(variant(name = "Hour"), variant(name = "Day"))]
struct BucketSize {}

#[entity(
    store = ic_db::testing::FixtureStore,
    pk(fields = ["collection_id", "kind", "bucket", "start"]),
    fields(
        field(name = "collection_id", value(item(prim = "Ulid")), references(entity = "Collection")),
        field(name = "kind", value(item(is = "ActivityKind"))),
        field(name = "bucket", value(item(is = "BucketSize"))),
        field(name = "start", value(item(prim = "Timestamp"))),
        field(name = "total", value(item(prim = "Nat32")))
    )
)]
struct Activity {}

#[test]
fn activity_ranges_seek_to_the_time_bound_in_one_series() {
    let runtime = host(VectorMemory::default());
    let slot = StableKey::parse("test.db.v1").unwrap();
    let schema = || Schema::new(&[Collection::SCHEMA, Activity::SCHEMA]).unwrap();
    let mut db = Database::create(runtime.open_memory(&slot).unwrap(), schema(), [8; 16]).unwrap();
    let owner = Ulid::from_u128(1);
    let time = Timestamp::from_millis;
    let row = |collection_id, kind, bucket, start| Activity {
        collection_id,
        kind,
        bucket,
        start: time(start),
        total: 1,
    };
    let key = row(owner, ActivityKind::Mint, BucketSize::Hour, -2).key();
    let mut batch = Batch::new();
    batch.insert(&row(owner, key.kind, key.bucket, -2)).unwrap();
    assert!(matches!(db.commit(batch), Err(Error::ReferenceViolation)));
    let mut batch = Batch::new();
    for collection_id in [owner, Ulid::from_u128(2)] {
        batch.insert(&Collection { id: collection_id }).unwrap();
        for kind in [ActivityKind::Transfer, ActivityKind::Mint] {
            for bucket in [BucketSize::Hour, BucketSize::Day] {
                for start in -24..24 {
                    batch
                        .insert(&row(collection_id, kind, bucket, start))
                        .unwrap();
                }
            }
        }
    }
    db.commit(batch).unwrap();
    let mut batch = Batch::new();
    batch.insert(&row(owner, key.kind, key.bucket, -2)).unwrap();
    assert!(matches!(db.commit(batch), Err(Error::Exists)));
    assert_eq!(db.get::<Activity>(key).unwrap().unwrap().key(), key);
    assert_eq!(
        db.query::<Activity>()
            .by_id(key)
            .work_limit(1)
            .first()
            .unwrap()
            .unwrap()
            .key(),
        key
    );
    let mut updated = db.get::<Activity>(key).unwrap().unwrap();
    updated.total = 19;
    let mut batch = Batch::new();
    batch.replace(&updated).unwrap();
    db.commit(batch).unwrap();
    let next = db
        .page::<Activity>(Some(key), 1)
        .unwrap()
        .next_after
        .unwrap();
    assert_eq!(
        next,
        ActivityKey {
            start: time(-1),
            ..key
        }
    );
    assert!(matches!(
        BucketSize::try_from(ic_db::__private::KeyComponent::from(key.kind)),
        Err(Error::Corrupt)
    ));
    let mut batch = Batch::new();
    batch.delete::<Collection>(owner).unwrap();
    assert!(matches!(db.commit(batch), Err(Error::ReferenceViolation)));

    fn series(db: &Database, owner: Ulid) -> ic_db::Query<'_, Activity> {
        db.query::<Activity>()
            .eq(Activity::COLLECTION_ID, owner)
            .eq(Activity::KIND, &ActivityKind::Mint)
            .eq(Activity::BUCKET, &BucketSize::Hour)
    }
    fn window(db: &Database, owner: Ulid) -> ic_db::Query<'_, Activity> {
        series(db, owner)
            .filter_range(
                Activity::START,
                Timestamp::from_millis(-2)..Timestamp::from_millis(2),
            )
            .order_asc(Activity::START)
            .limit(2)
            .work_limit(2)
    }
    let count = series(&db, owner)
        .filter_range(Activity::START, time(-2)..time(2))
        .work_limit(4)
        .count()
        .unwrap();
    assert_eq!((count.value, count.examined, count.fetched), (4, 4, 0));
    #[cfg(feature = "explain")]
    {
        let plan = window(&db, owner).explain().unwrap();
        assert_eq!(plan.index, None);
        assert!(!plan.requires_sort && plan.residual.is_empty());
        assert_eq!(
            plan.range_predicates
                .iter()
                .filter(|clause| clause[0].field == Activity::START)
                .count(),
            2
        );
    }
    let first = window(&db, owner).fetch().unwrap();
    assert_eq!(first.examined, 2);
    assert_eq!(
        first
            .rows
            .iter()
            .map(|r| r.start.as_millis())
            .collect::<Vec<_>>(),
        [-2, -1]
    );
    let cursor = first.next.unwrap().to_bytes();
    // The cursor position uses canonical unit-enum ordinals and signed time order.
    let mut position = vec![2];
    position.extend(Activity::SCHEMA.id.to_be_bytes());
    position.extend(owner.to_bytes());
    position.extend([0, 1]); // Mint, Hour
    position.extend(((-1_i64 as u64) ^ (1 << 63)).to_be_bytes());
    assert_eq!(&cursor[34..], position);
    let mut corrupt = cursor.clone();
    corrupt[34 + 5 + 16] = 2;
    let corrupt = ic_db::QueryCursor::from_bytes(&corrupt).unwrap();
    assert!(matches!(
        window(&db, owner).after(&corrupt).fetch(),
        Err(Error::InvalidCursor)
    ));
    drop(db);
    let mut db = Database::open(runtime.open_memory(&slot).unwrap(), schema()).unwrap();
    let cursor = ic_db::QueryCursor::from_bytes(&cursor).unwrap();
    let second = window(&db, owner).after(&cursor).fetch().unwrap();
    assert_eq!(second.examined, 2);
    assert_eq!(
        second
            .rows
            .iter()
            .map(|r| r.start.as_millis())
            .collect::<Vec<_>>(),
        [0, 1]
    );
    let prior = |from| {
        series(&db, owner)
            .lt(Activity::START, time(from))
            .order_desc(Activity::START)
            .work_limit(1)
            .first()
            .unwrap()
    };
    assert_eq!(prior(-2).unwrap().start, time(-3));
    assert!(prior(-24).is_none());
    let mut batch = Batch::new();
    batch.delete::<Activity>(key).unwrap();
    db.commit(batch).unwrap();
    assert!(db.get::<Activity>(key).unwrap().is_none());
}
