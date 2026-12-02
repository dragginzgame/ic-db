//! Exact account/subaccount bytes and one identity for the default account.

#[path = "support/fingerprint.rs"]
mod fingerprint;
#[path = "support/raw_map.rs"]
pub mod raw_map;
#[path = "support/host.rs"]
mod test_host;
use crate::raw_map::RawMap;
use ic_db::design::prelude::*;
use ic_db::{Batch, Database, Error, IndexValue};
use ic_storage::{StableKey, VectorMemory};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use test_host::host;

///
/// AccountRow
/// Exercises indexed access by `zone`, `value`, `id`, `sub` and `maybe` on rows keyed by `id`.
///

#[entity(
    store = ic_db::testing::FixtureStore,
    pk(field = "id"),
    index(fields = ["zone", "value", "id"]),
    index(fields = ["zone", "sub", "id"]),
    index(field = "maybe", unique, present_only),
    fields(
        field(name = "id", value(item(prim = "Nat64"))),
        field(name = "maybe", value(opt, item(prim = "Account"))),
        field(name = "sub", value(item(prim = "Subaccount"))),
        field(name = "value", value(item(prim = "Account"))),
        field(name = "zone", value(item(prim = "Bool")))
    )
)]
struct AccountRow {}

///
/// Owners
/// Stores up to 4 distinct `Account` values.
///

#[set(item(prim = "Account"), max_items = 4)]
struct Owners {}

///
/// Allocations
/// Maps up to 3 `Account` keys to optional `Subaccount` values.
///

#[map(
    key(prim = "Account"),
    value(opt, item(prim = "Subaccount")),
    max_items = 3
)]
struct Allocations {}

///
/// Collections
/// Stores `list`, `map` and `set` under the `id` primary key.
///

#[entity(
    store = ic_db::testing::FixtureStore,
    pk(field = "id"),
    fields(
        field(name = "id", value(item(prim = "Nat64"))),
        field(name = "list", value(many, max_items = 2, item(prim = "Account"))),
        field(name = "map", value(item(is = "Allocations"))),
        field(name = "set", value(item(is = "Owners")))
    )
)]
struct Collections {}
fn account(owner: &[u8], subaccount: Option<Subaccount>) -> Account {
    Account {
        owner: Principal::from_slice(owner),
        subaccount,
    }
}

fn accounts() -> Vec<Account> {
    vec![
        account(&[], None),
        account(&[], Some([255; 32])),
        account(&[4], None),
        account(&[4], Some([1; 32])),
        account(&[4], Some([255; 32])),
        account(&[0, 0], None),
        account(&[0, 0], Some([1; 32])),
        account(&[255; 29], Some([255; 32])),
    ]
}

fn key(value: IndexValue<'_>) -> Vec<u8> {
    ic_db::__private::encode_index(
        &[ic_db::__private::IndexComponent {
            value,
            optional: false,
        }],
        false,
    )
    .unwrap()
}

#[test]
fn default_identity_and_exact_fixed_bytes_share_one_canonical_representation() {
    // Independent byte framing and SHA-256.
    fingerprint::check(
        Schema::new(&[AccountRow::SCHEMA]).unwrap().fingerprint(),
        "92b4037b7468af7ccf5ab9554e5987d617dabdd0b4db2a8aa53558924afb58bc",
    );
    for len in 0..=29 {
        let owner = vec![0xa5; len];
        let default = account(&owner, None);
        let zero = account(&owner, Some([0; 32]));
        assert_eq!(default, zero);
        assert_eq!(HashSet::from([default, zero]).len(), 1);
        assert_eq!(BTreeSet::from([default, zero]).len(), 1);
        assert_eq!(key(default.into()), key(zero.into()));
        for subaccount in [None, Some([0; 32]), Some([1; 32]), Some([255; 32])] {
            let value = account(&owner, subaccount);
            let row = AccountRow {
                id: 7,
                maybe: Some(value),
                sub: [255; 32],
                value,
                zone: true,
            };
            let decoded = AccountRow::decode(&row.encode().unwrap()).unwrap();
            assert_eq!(decoded, row);
            assert_eq!(
                decoded.value.subaccount,
                subaccount.filter(|s| *s != [0; 32])
            );
        }
    }
    let sequence: Subaccount = std::array::from_fn(|i| i as u8 + 1);
    let row = AccountRow {
        id: 7,
        maybe: None,
        sub: sequence,
        value: account(&[4], Some([0; 32])),
        zone: true,
    };
    let mut golden = vec![7, 0, 0, 0, 0, 0, 0, 0, 0];
    golden.push(1);
    golden.extend(1_u8..=32);
    golden.extend([1, 0, 0, 0, 4]);
    golden.push(0);
    golden.push(1);
    assert_eq!(row.encode().unwrap(), golden);
    assert_eq!(AccountRow::decode(&golden).unwrap().value.subaccount, None);
    // The optional Account itself is not the same as an absent subaccount.
    let mut present = row.clone();
    present.maybe = Some(account(&[], None));
    assert_ne!(row.encode().unwrap(), present.encode().unwrap());
    for end in 0..golden.len() {
        assert!(matches!(
            AccountRow::decode(&golden[..end]),
            Err(Error::Corrupt)
        ));
    }
    let mut excess = golden.clone();
    excess.push(0);
    assert!(matches!(AccountRow::decode(&excess), Err(Error::Corrupt)));
    for suffix in [vec![2], vec![1; 32], [vec![1], vec![0; 32]].concat()] {
        let mut bad = golden.clone();
        bad.splice(47..48, suffix);
        assert!(matches!(AccountRow::decode(&bad), Err(Error::Corrupt)));
    }
    let mut bad = golden.clone();
    bad[42..46].copy_from_slice(&30_u32.to_le_bytes());
    assert!(matches!(AccountRow::decode(&bad), Err(Error::Corrupt)));
    let mut short = golden;
    short.remove(9);
    assert!(matches!(AccountRow::decode(&short), Err(Error::Corrupt)));
}

#[test]
fn ordered_components_follow_owner_then_effective_subaccount() {
    let values = accounts();
    for (i, a) in values.iter().enumerate() {
        for (j, b) in values.iter().enumerate() {
            assert_eq!(a.cmp(b), i.cmp(&j));
            assert_eq!(key((*a).into()).cmp(&key((*b).into())), i.cmp(&j));
        }
    }
    let mut literal = vec![1, 4, 1];
    literal.extend([255; 32]);
    assert_eq!(key(account(&[4], Some([255; 32])).into()), literal);
    let bytes: Subaccount = std::array::from_fn(|i| i as u8);
    assert_eq!(key(bytes.into()), [&[1][..], &bytes].concat());
    assert_eq!(key([0; 32].into()), [0]);
    for (a, b) in [([0; 32], [1; 32]), ([1; 32], [255; 32])] {
        assert!(key(a.into()) < key(b.into()));
    }
}

#[test]
fn indexed_default_account_refusal_noop_and_final_state_exchange() {
    let backing = VectorMemory::default();
    let runtime = host(backing.clone());
    let slot = StableKey::parse("test.db.v1").unwrap();
    let schema = || Schema::new(&[AccountRow::SCHEMA]).unwrap();
    let mut db = Database::create(runtime.open_memory(&slot).unwrap(), schema(), [8; 16]).unwrap();
    let mut rows: Vec<_> = accounts()
        .into_iter()
        .enumerate()
        .map(|(n, value)| AccountRow {
            id: n as u64 + 1,
            maybe: Some(value),
            sub: [n as u8; 32],
            value,
            zone: true,
        })
        .collect();
    let mut batch = Batch::new();
    for r in rows.iter().rev() {
        batch.insert(r).unwrap();
    }
    db.commit(batch).unwrap();
    for index in ["zone,value,id", "zone,sub,id"] {
        assert_eq!(
            db.index_prefix::<AccountRow>(index, &[true.into()], 32)
                .unwrap()
                .into_iter()
                .map(|r| r.id)
                .collect::<Vec<_>>(),
            (1..=8).collect::<Vec<_>>()
        );
    }
    assert!(matches!(
        db.index_prefix::<AccountRow>(
            "zone,value,id",
            &[true.into(), Principal::anonymous().into()],
            32
        ),
        Err(Error::InvalidOperand)
    ));
    assert!(matches!(
        db.index_prefix::<AccountRow>("zone,sub,id", &[true.into(), ic_db::U256::ZERO.into()], 32),
        Err(Error::InvalidOperand)
    ));
    let before = backing.borrow().clone();
    let zero = account(&[4], Some([0; 32]));
    let row = AccountRow {
        value: zero,
        maybe: Some(zero),
        ..rows[2].clone()
    };
    let mut b = Batch::new();
    b.replace(&row).unwrap();
    db.commit(b).unwrap();
    assert_eq!(*backing.borrow(), before);
    let mut b = Batch::new();
    b.insert(&AccountRow { id: 9, ..row }).unwrap();
    assert!(matches!(db.commit(b), Err(Error::UniqueViolation)));
    assert_eq!(*backing.borrow(), before);
    let first = rows[2].maybe;
    rows[2].maybe = rows[7].maybe;
    rows[7].maybe = first;
    let mut b = Batch::new();
    b.replace(&rows[2]).unwrap();
    b.replace(&rows[7]).unwrap();
    db.commit(b).unwrap();
    assert_eq!(
        db.index_prefix::<AccountRow>("maybe", &[zero.into()], 32)
            .unwrap()[0]
            .id,
        8
    );
    drop(db);
    let db = Database::open(runtime.open_memory(&slot).unwrap(), schema()).unwrap();
    for row in rows {
        assert_eq!(db.get::<AccountRow>(row.id).unwrap(), Some(row));
    }
    drop(db);
    let mut raw = RawMap::load(runtime.open_memory(&slot).unwrap());
    let index = AccountRow::SCHEMA
        .indexes
        .iter()
        .find(|i| i.name == "zone,value,id")
        .unwrap();
    let mut physical = vec![3];
    physical.extend(AccountRow::SCHEMA.id.to_be_bytes());
    physical.extend(index.id.to_be_bytes());
    physical.extend([1, 1, 4, 1]);
    physical.extend([255; 32]);
    physical.extend(5_u64.to_be_bytes());
    physical.extend(5_u64.to_be_bytes());
    assert!(raw.get(&physical).is_some());
    raw.remove(&physical);
    physical[10] = 30;
    raw.insert(physical, 5_u64.to_be_bytes().to_vec());
    drop(raw);
    let db = Database::open(runtime.open_memory(&slot).unwrap(), schema()).unwrap();
    assert!(matches!(
        db.index_prefix::<AccountRow>("zone,value,id", &[true.into()], 32),
        Err(Error::Corrupt)
    ));
}

#[test]
fn collections_cannot_hide_duplicate_default_accounts_or_malformed_owners() {
    let default = account(&[], None);
    let zero = account(&[], Some([0; 32]));
    let other = account(&[4], Some([1; 32]));
    let row = Collections {
        id: 1,
        list: vec![default, zero],
        map: Allocations(BTreeMap::from([(default, None), (other, Some([255; 32]))])),
        set: Owners(BTreeSet::from([default, zero, other])),
    };
    assert_eq!(row.set.0.len(), 2);
    let bytes = row.encode().unwrap();
    assert_eq!(Collections::decode(&bytes).unwrap(), row);
    let mut present_zero = row.clone();
    present_zero.map.0.insert(default, Some([0; 32]));
    let encoded = present_zero.encode().unwrap();
    assert_eq!(encoded.len(), bytes.len() + 1);
    assert_eq!(Collections::decode(&encoded).unwrap(), present_zero);
    // Two five-byte list items place the first map key at 26, followed by its absent value.
    let mut duplicate = bytes.clone();
    duplicate.splice(32..70, [0; 5]);
    assert!(matches!(
        Collections::decode(&duplicate),
        Err(Error::Corrupt)
    ));
    let backing = VectorMemory::default();
    let runtime = host(backing.clone());
    let slot = StableKey::parse("test.db.v1").unwrap();
    let schema = || Schema::new(&[Collections::SCHEMA]).unwrap();
    let mut db = Database::create(runtime.open_memory(&slot).unwrap(), schema(), [8; 16]).unwrap();
    let mut b = Batch::new();
    b.insert(&row).unwrap();
    db.commit(b).unwrap();
    for (field, needle, expected) in [
        (Collections::LIST, zero, 1),
        (Collections::LIST, other, 0),
        (Collections::SET, zero, 1),
    ] {
        let count = db
            .query::<Collections>()
            .filter(field, ic_db::Comparison::Contains, needle)
            .count()
            .unwrap();
        assert_eq!(count.value, expected);
    }
    drop(db);
    let mut raw = RawMap::load(runtime.open_memory(&slot).unwrap());
    let mut rk = vec![2];
    rk.extend(Collections::SCHEMA.id.to_be_bytes());
    rk.extend(1_u64.to_be_bytes());
    let mut bad = bytes;
    bad[12..16].copy_from_slice(&u32::MAX.to_le_bytes());
    raw.insert(rk, bad);
    drop(raw);
    let mut db = Database::open(runtime.open_memory(&slot).unwrap(), schema()).unwrap();
    let before = backing.borrow().clone();
    let mut b = Batch::new();
    b.delete::<Collections>(1).unwrap();
    assert!(matches!(db.commit(b), Err(Error::Corrupt)));
    assert_eq!(*backing.borrow(), before);
}

///
/// LargeAccounts
/// Stores `values` under the `id` primary key.
///

#[entity(
    store = ic_db::testing::FixtureStore,
    pk(field = "id"),
    fields(
        field(name = "id", value(item(prim = "Nat64"))),
        field(name = "values", value(many, max_items = 64, item(prim = "Account")))
    )
)]
struct LargeAccounts {}
#[test]
fn account_lists_respect_the_row_byte_budget() {
    let mut row = LargeAccounts {
        id: 1,
        values: vec![account(&[255; 29], Some([255; 32])); 61],
    };
    let bytes = row.encode().unwrap();
    assert_eq!(bytes.len(), 4038);
    assert_eq!(LargeAccounts::decode(&bytes).unwrap(), row);
    row.values.push(row.values[0]);
    assert!(matches!(row.encode(), Err(Error::Limit)));
    let mut bad = bytes;
    bad[8..12].copy_from_slice(&62_u32.to_le_bytes());
    bad.extend([29, 0, 0, 0]);
    bad.extend([255; 29]);
    bad.push(1);
    bad.extend([255; 32]);
    assert!(matches!(LargeAccounts::decode(&bad), Err(Error::Corrupt)));
}

///
/// ProjectProfile
/// Keeps a checked subject and an unrestricted discovery principal.
///

#[entity(
    store = ic_db::testing::FixtureStore,
    pk(field = "id"),
    index(field = "subject", unique),
    fields(
        field(name = "id", value(item(prim = "Nat64"))),
        field(name = "discovery", value(item(prim = "Principal"))),
        field(name = "subject", value(item(is = "ic_db::types::NonAnonymousPrincipal")))
    )
)]
struct ProjectProfile {}

#[test]
fn describe_distinguishes_a_checked_principal_from_an_unrestricted_field() {
    let schema = Schema::new(&[ProjectProfile::SCHEMA]).unwrap();
    let view = serde_json::to_value(schema.describe(None).unwrap()).unwrap();
    assert_eq!(view["types"][0]["name"], "NonAnonymousPrincipal");
    assert_eq!(
        view["types"][0]["body"]["Checked"],
        serde_json::json!({
            "primitive": "Principal", "rule": "NonAnonymous"
        })
    );
    let fields = &view["entities"][0]["fields"];
    assert_eq!(fields[0]["value"], "Principal");
    assert_eq!(fields[2]["value"]["Named"]["name"], "NonAnonymousPrincipal");
}

#[test]
fn project_subject_is_checked_on_construction_and_retained_reads() {
    let anon = Principal::anonymous();
    assert!(matches!(
        NonAnonymousPrincipal::try_from(anon),
        Err(Error::InvalidOperand)
    ));
    let subject = NonAnonymousPrincipal::try_from(Principal::management_canister()).unwrap();
    let profile = ProjectProfile {
        id: 1,
        discovery: anon,
        subject,
    };
    let runtime = host(VectorMemory::default());
    let slot = StableKey::parse("test.db.v1").unwrap();
    let schema = || Schema::new(&[ProjectProfile::SCHEMA]).unwrap();
    let mut db = Database::create(runtime.open_memory(&slot).unwrap(), schema(), [1; 16]).unwrap();
    let mut batch = Batch::new();
    batch.insert(&profile).unwrap();
    db.commit(batch).unwrap();
    assert_eq!(
        db.query::<ProjectProfile>()
            .eq(ProjectProfile::SUBJECT, subject)
            .try_one()
            .unwrap(),
        Some(profile.clone())
    );
    assert!(matches!(
        db.query::<ProjectProfile>()
            .eq(ProjectProfile::SUBJECT, anon)
            .fetch(),
        Err(Error::InvalidOperand)
    ));
    let attempt = |db: &mut Database| -> Result<(), Error> {
        let mut batch = Batch::new();
        batch.insert(&ProjectProfile {
            id: 2,
            subject: Principal::from_slice(&[9]).try_into()?,
            ..profile
        })?;
        batch.replace(&ProjectProfile {
            subject: anon.try_into()?,
            ..profile
        })?;
        db.commit(batch)
    };
    assert!(matches!(attempt(&mut db), Err(Error::InvalidOperand)));
    assert_eq!(db.cardinality::<ProjectProfile>().unwrap(), 1);
    assert_eq!(db.get::<ProjectProfile>(1).unwrap(), Some(profile));
    drop(db);

    // Independent stored fixture in canonical field order: discovery, id, subject.
    let mut row = vec![1, 0, 0, 0, 4];
    row.extend(1_u64.to_le_bytes());
    row.extend([1, 0, 0, 0, 4]);
    let mut key = vec![2];
    key.extend(ProjectProfile::SCHEMA.id.to_be_bytes());
    key.extend(1_u64.to_be_bytes());
    let mut raw = RawMap::load(runtime.open_memory(&slot).unwrap());
    assert!(raw.insert(key, row).is_some());
    drop(raw);
    let db = Database::open(runtime.open_memory(&slot).unwrap(), schema()).unwrap();
    assert!(matches!(db.get::<ProjectProfile>(1), Err(Error::Corrupt)));
    assert!(matches!(
        db.query::<ProjectProfile>().select(|e| e.id).fetch(),
        Err(Error::Corrupt)
    ));
}

#[test]
fn adopting_a_checked_subject_requires_schema_admission() {
    // Keep both logical names and the underlying primitive identical. Only the rule changes.
    #[newtype(name = "NonAnonymousPrincipal", item(prim = "Principal"))]
    struct OldSubject {}

    #[entity(
        name = "ProjectProfile",
        store = ic_db::testing::FixtureStore,
        pk(field = "id"),
        index(field = "subject", unique),
        fields(
            field(name = "id", value(item(prim = "Nat64"))),
            field(name = "discovery", value(item(prim = "Principal"))),
            field(name = "subject", value(item(is = "OldSubject")))
        )
    )]
    struct OldProfile {}

    let old = || Schema::new(&[OldProfile::SCHEMA]).unwrap();
    let new = Schema::new(&[ProjectProfile::SCHEMA]).unwrap();
    assert_ne!(old().fingerprint(), new.fingerprint());
    let unchecked = serde_json::to_value(old().describe(None).unwrap()).unwrap();
    assert_eq!(
        unchecked["types"][0]["body"],
        serde_json::json!({"Wrapped": "Principal"})
    );
    let fixture = ic_db::testing::Fixture::new("test.profiles.v1");
    let row = OldProfile {
        id: 1,
        discovery: Principal::anonymous(),
        subject: OldSubject(Principal::anonymous()),
    };
    let mut db = fixture.create(old(), [1; 16]).unwrap();
    let mut batch = Batch::new();
    batch.insert(&row).unwrap();
    db.commit(batch).unwrap();
    drop(db);
    assert!(fixture.open(new).is_err());
    assert_eq!(
        fixture.open(old()).unwrap().get::<OldProfile>(1).unwrap(),
        Some(row)
    );
}
