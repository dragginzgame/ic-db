//! Complete reads, ordered equality ranges and widened positional reads.
use super::*;

#[test]
fn complete_collection_checks_rows_work_bytes_and_projection() {
    let runtime = host(VectorMemory::default());
    let db = create(&runtime, 1);
    let q = || db.query::<Entry>().order_desc(Entry::ID);
    assert_eq!(
        ids(&q().work_limit(8).collect_bounded(8).unwrap()),
        (1..=8).rev().collect::<Vec<_>>()
    );
    assert!(matches!(q().collect_bounded(7), Err(Error::Limit)));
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
    assert!(matches!(q().collect_bounded(0), Err(Error::Limit)));
    let cursor = q().limit(1).fetch().unwrap().next.unwrap();
    assert!(matches!(
        q().after(Some(&cursor)).collect_bounded(8),
        Err(Error::InvalidQuery)
    ));
    assert_eq!(
        q().select(|e| e.id).collect_bounded(8).unwrap(),
        (1..=8).rev().collect::<Vec<_>>()
    );
    assert_eq!(q().collect_bounded_as::<Summary>(8).unwrap()[0].amount, 80);
    assert!(matches!(
        db.query::<Entry>()
            .order_by(&[Entry::CATEGORY, Entry::ID])
            .collect_bounded(7),
        Err(Error::Limit)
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
