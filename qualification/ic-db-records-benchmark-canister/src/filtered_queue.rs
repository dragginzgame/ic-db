//! Compare the same queue operations with a complete and a filtered index.
use super::{database, measure, transport};
use ic_db::design::prelude::*;
use ic_db::{Batch, QueryCursor};

macro_rules! queue {
    ($row:ident, $($index:tt)*) => {
        #[entity(store=crate::RecordsStore, pk(field="id"), index($($index)*),
            fields(field(name="id",value(item(prim="Nat64"))),
                field(name="pending",value(item(prim="Bool"))),
                field(name="priority",value(item(prim="Nat32")))))]
        pub(super) struct $row {}
    }
}
queue!(Dense, fields = ["pending", "priority"]);
queue!(Sparse, field = "priority", filter(pending = true));

#[ic_platform_runtime::update(runtime=ic_platform_runtime, name="queue_write", guard=transport::admit::<224>, decode=transport::decode::<_,224>, encode=transport::encode::<_,224>, max_bytes=65_536,on_error=transport::endpoint_error)]
fn queue_write(
    (sparse, first, count, pending, replace, trap): (bool, u64, u32, bool, bool, bool),
) -> u64 {
    measure(|| {
        let mut db = database();
        let mut batch = Batch::new();
        for id in first..first + u64::from(count) {
            let priority = (id % 7) as u32;
            macro_rules! stage {
                ($entity:ident) => {{
                    let row = $entity {
                        id,
                        priority,
                        pending,
                    };
                    if replace {
                        batch.replace(&row)
                    } else {
                        batch
                            .insert_input(
                                $entity::insert().id(id).priority(priority).pending(pending),
                            )
                            .map(|_| ())
                    }
                }};
            }
            if sparse {
                stage!(Sparse)
            } else {
                stage!(Dense)
            }
            .unwrap();
        }
        db.commit(batch).unwrap();
        assert!(!trap, "rollback queue transition");
    })
    .1
}

#[ic_platform_runtime::query(runtime=ic_platform_runtime, name="queue_page", guard=transport::admit::<225>, decode=transport::decode::<_,225>, encode=transport::encode::<_,225>, max_bytes=65_536,on_error=transport::endpoint_error)]
fn queue_page((sparse, after): (bool, Option<Vec<u8>>)) -> ((Vec<u64>, Option<Vec<u8>>), u64) {
    measure(|| {
        let db = database();
        let cursor = after
            .as_deref()
            .map(QueryCursor::from_bytes)
            .transpose()
            .unwrap();
        macro_rules! page {
            ($entity:ident) => {
                db.query::<$entity>()
                    .eq("pending", true)
                    .order_asc("priority")
                    .limit(2)
                    .after(cursor.as_ref())
                    .select(|e| e.id)
                    .fetch()
                    .unwrap()
            };
        }
        let page = if sparse { page!(Sparse) } else { page!(Dense) };
        (page.rows, page.next.map(|c| c.to_bytes()))
    })
}

#[ic_platform_runtime::query(runtime=ic_platform_runtime, name="queue_size", guard=transport::admit::<226>, decode=transport::decode::<_,226>, encode=transport::encode::<_,226>, max_bytes=65_536,on_error=transport::endpoint_error)]
fn queue_size((): ()) -> (u64, u64) {
    let host = super::runtime();
    let map = ic_db::testing::raw_map::RawMap::load(
        host.open_memory(&ic_storage::StableKey::parse(super::KEY).unwrap())
            .unwrap(),
    );
    map.range(vec![3]..vec![4]).fold((0, 0), |(n, size), e| {
        (n + 1, size + (e.key().len() + e.value().len()) as u64)
    })
}
