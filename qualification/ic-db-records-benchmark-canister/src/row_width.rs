//! Instruction costs for a blob followed by a scalar projection.
use super::{database, measure, transport};
use ic_db::Batch;
use ic_db::design::prelude::*;

#[entity(
    store = crate::RecordsStore,
    pk(field = "id"),
    max_row_bytes = 131072,
    fields(
        field(name = "id", value(item(prim = "Nat64"))),
        field(name = "payload", value(item(prim = "Blob", max_bytes = 131072))),
        field(name = "revision", value(item(prim = "Nat64")))
    )
)]
pub(crate) struct Profile {}

// write_profile
// Insert or replace one profile of the supplied encoded size.
// guard  : private fixture frame.
#[ic_platform_runtime::update(
    runtime = ic_platform_runtime,
    name = "write_profile",
    guard = transport::admit::<240>,
    decode = transport::decode::<_, 240>,
    encode = transport::encode::<_, 240>,
    max_bytes = 65_536,
    on_error = transport::endpoint_error
)]
fn write_profile((size, revision): (u32, u64)) -> u64 {
    assert!((20..=Profile::SCHEMA.max_row_bytes).contains(&(size as usize)));
    measure(|| {
        let row = Profile {
            id: 1,
            payload: vec![7; size as usize - 20],
            revision,
        };
        let mut db = database();
        let mut batch = Batch::new();
        if revision == 1 {
            batch.insert(&row).unwrap();
        } else {
            batch.replace(&row).unwrap();
        }
        db.commit(batch).unwrap();
    })
    .1
}

// read_profile
// Read the whole profile or project the scalar located after its blob.
// guard  : private fixture frame.
#[ic_platform_runtime::query(
    runtime = ic_platform_runtime,
    name = "read_profile",
    guard = transport::admit::<241>,
    decode = transport::decode::<_, 241>,
    encode = transport::encode::<_, 241>,
    max_bytes = 65_536,
    on_error = transport::endpoint_error
)]
fn read_profile(project: bool) -> (u64, u64) {
    measure(|| {
        let db = database();
        if project {
            db.query::<Profile>()
                .select(|p| p.revision)
                .fetch()
                .unwrap()
                .rows[0]
        } else {
            let row = db.get::<Profile>(1).unwrap().unwrap();
            assert_eq!(row.payload.last(), Some(&7));
            row.revision
        }
    })
}
