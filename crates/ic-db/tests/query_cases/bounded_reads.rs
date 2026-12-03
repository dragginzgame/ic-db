//! Complete reads, ordered equality ranges and widened positional reads.
use super::*;
use ic_db::design::prelude::*;

#[test]
fn ranked_reads_prove_winners_without_exposing_a_partial_page() {
    let runtime = host(VectorMemory::default());
    let db = create(&runtime, 1);
    let indexed = || db.query::<Entry>().order_asc(Entry::ID);
    let sorted = || {
        db.query::<Entry>()
            .order_by(&[Entry::AMOUNT, Entry::CATEGORY])
    };
    let page = indexed().limit(2).fetch().unwrap();
    let cursor = page.next.unwrap();
    assert_eq!(
        indexed()
            .work_limit(2)
            .select(|r| r.id)
            .top(2)
            .unwrap()
            .rows,
        [1, 2]
    );
    assert!(matches!(indexed().work_limit(1).top(2), Err(Error::Limit)));
    assert!(matches!(
        indexed().after(&cursor).top(2),
        Err(Error::InvalidQuery)
    ));
    assert!(matches!(indexed().limit(0).top(1), Err(Error::Limit)));
    for n in [0, 33] {
        assert!(matches!(indexed().top(n), Err(Error::Limit)));
    }
    assert!(matches!(
        sorted().limit(2).select(|r| r.id).fetch(),
        Err(Error::TooManyRows)
    ));
    let complete = sorted().limit(8).select(|r| r.id).fetch().unwrap();
    assert!(complete.next.is_none());
    assert_eq!(
        sorted().select(|r| r.id).top(2).unwrap().rows,
        complete.rows[..2]
    );
    assert_eq!(
        ids(&indexed()
            .reverse_order()
            .reverse_order()
            .top(2)
            .unwrap()
            .rows),
        [1, 2]
    );
}

#[test]
fn complete_collection_checks_rows_work_bytes_and_projection() {
    let runtime = host(VectorMemory::default());
    let db = create(&runtime, 1);
    let q = || db.query::<Entry>().order_desc(Entry::ID);
    assert_eq!(
        ids(&q().work_limit(8).collect_bounded(8).unwrap()),
        (1..=8).rev().collect::<Vec<_>>()
    );
    assert!(matches!(q().collect_bounded(7), Err(Error::TooManyRows)));
    assert!(matches!(
        q().work_limit(7).collect_bounded(8),
        Err(Error::Limit)
    ));
    assert!(matches!(
        q().test_output_limit(200).collect_bounded(8),
        Err(Error::Limit)
    ));
    assert!(
        q().eq(Entry::ID, 99_u64)
            .collect_bounded(0)
            .unwrap()
            .is_empty()
    );
    assert!(matches!(q().collect_bounded(0), Err(Error::TooManyRows)));
    let cursor = q().limit(1).fetch().unwrap().next.unwrap();
    assert!(matches!(
        q().after(Some(&cursor)).collect_bounded(8),
        Err(Error::InvalidQuery)
    ));
    assert_eq!(
        q().select(|e| e.id).collect_bounded(8).unwrap(),
        (1..=8).rev().collect::<Vec<_>>()
    );
    assert_eq!(
        q().select_as::<Summary>().collect_bounded(8).unwrap()[0].amount,
        80
    );
    assert!(matches!(
        db.query::<Entry>()
            .order_by(&[Entry::CATEGORY, Entry::ID])
            .collect_bounded(7),
        Err(Error::TooManyRows)
    ));
}

#[test]
fn complete_collection_distinguishes_a_late_match_from_overflow() {
    let runtime = host(VectorMemory::default());
    let mut db = create(&runtime, 1);
    let mut batch = Batch::new();
    for id in 9..=300 {
        let mut entry = row(id);
        if id == 300 {
            entry.payload = vec![9];
        }
        batch.insert(&entry).unwrap();
    }
    db.commit(batch).unwrap();

    let query = || {
        db.query::<Entry>()
            .eq(Entry::PAYLOAD, &[9_u8][..])
            .work_limit(257)
    };
    assert!(matches!(query().collect_bounded(1), Err(Error::Limit)));
    let first = query().fetch().unwrap();
    assert!(first.rows.is_empty());
    let last = query().after(first.next.as_ref().unwrap()).fetch().unwrap();
    assert_eq!(ids(&last.rows), [300]);
    assert!(last.next.is_none());
    assert_eq!(
        query()
            .work_limit(300)
            .select(|r| r.id)
            .collect_bounded(1)
            .unwrap(),
        [300]
    );
    assert!(matches!(
        query()
            .work_limit(300)
            .select_as::<Summary>()
            .collect_bounded(0),
        Err(Error::TooManyRows)
    ));
}

#[test]
fn positional_lookup_uses_all_128_slots() {
    let runtime = host(VectorMemory::default());
    let db = create(&runtime, 1);
    let keys: Vec<u64> = (0..128).map(|i| (i * 7) % 11).collect();
    let expected: Vec<_> = keys
        .iter()
        .map(|id| (1..=8).contains(id).then_some(*id))
        .collect();
    assert_eq!(
        db.get_many::<Entry>(&keys)
            .select(|e| e.id)
            .fetch()
            .unwrap(),
        expected
    );
    assert_eq!(
        db.get_many::<Entry>(&keys)
            .fetch()
            .unwrap()
            .into_iter()
            .map(|row| row.map(|e| e.id))
            .collect::<Vec<_>>(),
        expected
    );
}

#[test]
fn prefix_merge_pages_overlap_once_and_preserves_primary_resume_order() {
    #[entity(store=ic_db::testing::FixtureStore,pk(field="id"),index(field="src"),index(field="dst"),
        fields(field(name="id",value(item(prim="Nat64"))),field(name="src",value(item(prim="Nat8"))),
               field(name="dst",value(opt,item(prim="Nat8")))))]
    struct Edge {}
    let runtime = host(VectorMemory::default());
    let mut db = Database::create(
        runtime
            .open_memory(&StableKey::parse("test.db.v1").unwrap())
            .unwrap(),
        Schema::new(&[Edge::SCHEMA]).unwrap(),
        [9; 16],
    )
    .unwrap();
    let mut batch = Batch::new();
    for id in 1_u64..=40 {
        batch
            .insert(&Edge {
                id,
                src: (id % 4) as u8,
                dst: id.is_multiple_of(3).then_some(1),
            })
            .unwrap();
    }
    db.commit(batch).unwrap();
    let terms = [(Edge::SRC, C::Eq, 1_u8), (Edge::DST, C::Eq, 1_u8)];
    for reverse in [false, true] {
        let q = || {
            let query = db
                .query::<Edge>()
                .filter_any(&terms)
                .gte(Edge::ID, 5_u64)
                .lt(Edge::ID, 35_u64);
            if reverse {
                query.order_desc(Edge::ID)
            } else {
                query.order_asc(Edge::ID)
            }
        };
        #[cfg(feature = "explain")]
        assert_eq!(q().explain().unwrap().union_indexes.len(), 2);
        let mut expected: Vec<u64> = (5..35).filter(|id| id % 4 == 1 || id % 3 == 0).collect();
        if reverse {
            expected.reverse();
        }
        let mut cursor = None;
        let mut actual = Vec::new();
        for i in 0..100 {
            let page = q()
                .after(cursor.as_ref())
                .limit(3)
                .work_limit(if i % 2 == 0 { 3 } else { 1 })
                .select(|e| e.id)
                .fetch()
                .unwrap();
            actual.extend(page.rows);
            cursor = page.next;
            if cursor.is_none() {
                break;
            }
        }
        assert!(cursor.is_none());
        assert_eq!(actual, expected);
        let page = q().limit(32).fetch().unwrap();
        assert_eq!(page.fetched, expected.len());
        assert!(page.examined > page.fetched);
        assert_eq!(
            q().select(|e| e.id)
                .collect_bounded(expected.len())
                .unwrap(),
            expected
        );
    }
    let values = [1_u8, 3, 1];
    let actual = db
        .query::<Edge>()
        .filter_in(Edge::SRC, &values)
        .order_asc(Edge::ID)
        .select(|e| e.id)
        .collect_bounded(20)
        .unwrap();
    assert_eq!(actual, (1..=40).step_by(2).collect::<Vec<_>>());
}

#[test]
fn browse_pages_resume_with_only_the_exposed_fields() {
    use ic_db::{BrowseEntity, BrowseValue::Scalar};
    let host = host(VectorMemory::default());
    let db = create(&host, 1);
    let policy = [BrowseEntity {
        entity: "Entry",
        fields: &["id", "amount"],
    }];
    let first = db.browse_page(&policy, "Entry", None, 8, 20).unwrap();
    assert_eq!(first.fingerprint, db.schema().fingerprint());
    assert_eq!(
        first.columns().iter().map(|f| f.name).collect::<Vec<_>>(),
        ["amount", "id"]
    );
    assert_eq!(
        first.rows().collect::<Result<Vec<_>, _>>().unwrap(),
        [vec![
            Scalar(IndexValue::Nat64(10)),
            Scalar(IndexValue::Nat64(1))
        ]]
    );
    // A large Blob consumes only its marker. Each resume advances one complete owner.
    let blob_policy = [BrowseEntity {
        entity: "Entry",
        fields: &["id", "payload", "amount"],
    }];
    let mut position = None;
    for id in 1..=8 {
        let page = db
            .browse_page(&blob_policy, "Entry", position.as_ref(), 8, 20)
            .unwrap();
        assert_eq!(
            page.rows().collect::<Result<Vec<_>, _>>().unwrap(),
            [vec![
                Scalar((id * 10u64).into()),
                Scalar(id.into()),
                ic_db::BrowseValue::Truncated
            ]]
        );
        position = page.next;
    }
    if let Some(last) = position {
        let end = db
            .browse_page(&blob_policy, "Entry", Some(&last), 8, 20)
            .unwrap();
        assert!(end.next.is_none() && end.rows().len() == 0);
    }
    let markers = db.browse_page(&policy, "Entry", None, 1, 4).unwrap();
    assert_eq!(
        markers.rows().next().unwrap().unwrap(),
        vec![ic_db::BrowseValue::Truncated, ic_db::BrowseValue::Truncated]
    );
    assert!(matches!(
        db.browse_page(&policy, "Entry", None, 1, 3),
        Err(Error::Limit)
    ));
    for name in ["Other", "Missing"] {
        assert!(matches!(
            db.browse_page(&policy, name, None, 8, 16),
            Err(Error::UnknownEntity)
        ));
    }
    for fields in [&["amount"][..], &["id", "typo"], &["id", "id"]] {
        assert!(matches!(
            db.browse_page(
                &[BrowseEntity {
                    entity: "Entry",
                    fields
                }],
                "Entry",
                None,
                8,
                16
            ),
            Err(Error::InvalidQuery)
        ));
    }
    assert!(matches!(
        db.browse_page(&policy, "Entry", None, 33, 16),
        Err(Error::Limit)
    ));
    let mut cursor = first.next.unwrap();
    assert!(matches!(
        db.browse_page(
            &[BrowseEntity {
                entity: "Entry",
                fields: &["id"]
            }],
            "Entry",
            Some(&cursor),
            8,
            16
        ),
        Err(Error::InvalidCursor)
    ));
    let schema = db.schema().clone();
    drop(db);
    let db = Database::open(
        host.open_memory(&StableKey::parse("test.db.v1").unwrap())
            .unwrap(),
        schema,
    )
    .unwrap();
    let mut ids = vec![1u64];
    loop {
        let page = db
            .browse_page(&policy, "Entry", Some(&cursor), 2, 128)
            .unwrap();
        for row in page.rows() {
            let [
                Scalar(IndexValue::Nat64(amount)),
                Scalar(IndexValue::Nat64(id)),
            ] = row.unwrap()[..]
            else {
                panic!("expected two visible integers")
            };
            assert_eq!(amount, id * 10);
            ids.push(id);
        }
        let Some(next) = page.next else { break };
        cursor = next;
    }
    assert_eq!(ids, (1..=8).collect::<Vec<_>>());
    let fresh = crate::support::host(VectorMemory::default());
    let changed = Database::create(
        fresh
            .open_memory(&StableKey::parse("test.db.v1").unwrap())
            .unwrap(),
        Schema::new(&[Entry::SCHEMA]).unwrap(),
        [1; 16],
    )
    .unwrap();
    assert!(matches!(
        changed.browse_page(&policy, "Entry", Some(&cursor), 2, 128),
        Err(Error::InvalidCursor)
    ));
}
