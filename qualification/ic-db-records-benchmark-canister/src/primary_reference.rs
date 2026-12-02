//! Measure the cost of an additional secondary index with primary-key-backed references.
use super::{database, measure, transport};
use ic_db::design::prelude::*;
use ic_db::{Batch, Error};

#[entity(store=crate::RecordsStore,pk(field="id"),fields(field(name="id",value(item(prim="Nat64")))))]
pub(super) struct Parent {}

macro_rules! children {
    ($($index:tt)*) => {
        #[entity(store=crate::RecordsStore,pk(field="parent_id"), $($index)*
            fields(field(name="parent_id",value(item(prim="Nat64")),references(entity="Parent"))))]
        pub(super) struct Single {}

        #[entity(store=crate::RecordsStore,pk(fields=["parent_id","page"]), $($index)*
            fields(field(name="parent_id",value(item(prim="Nat64")),references(entity="Parent")),
                   field(name="page",value(item(prim="Nat32")))))]
        pub(super) struct Pages {}
    }
}

#[cfg(feature = "secondary-reference-control")]
children!(index(field = "parent_id"),);
#[cfg(not(feature = "secondary-reference-control"))]
children!();

#[ic_platform_runtime::update(runtime=ic_platform_runtime,name="reverse_write",guard=transport::admit::<233>,decode=transport::decode::<_,233>,encode=transport::encode::<_,233>,max_bytes=65_536,on_error=transport::endpoint_error)]
fn reverse_write((pages, op): (bool, u8)) -> (bool, u64) {
    measure(|| {
        let mut db = database();
        let mut batch = Batch::new();
        let count = if pages { 31 } else { 1 };
        match op {
            0 => {
                batch.insert_input(Parent::insert().id(7)).unwrap();
            }
            1 => {
                for page in 0..count {
                    if pages {
                        batch
                            .insert_input(Pages::insert().parent_id(7).page(page))
                            .unwrap();
                    } else {
                        batch.insert_input(Single::insert().parent_id(7)).unwrap();
                    }
                }
            }
            2 | 3 => {
                batch.delete::<Parent>(7).unwrap();
                let to_delete = if op == 2 { count - 1 } else { count };
                for page in 0..to_delete {
                    if pages {
                        batch
                            .delete::<Pages>(PagesKey { parent_id: 7, page })
                            .unwrap();
                    } else {
                        batch.delete::<Single>(7).unwrap();
                    }
                }
            }
            _ => panic!("unknown operation"),
        }
        match db.commit(batch) {
            Ok(()) => true,
            Err(Error::ReferenceViolation) => false,
            Err(error) => panic!("unexpected commit error {error:?}"),
        }
    })
}

#[ic_platform_runtime::query(runtime=ic_platform_runtime,name="reverse_storage",guard=transport::admit::<234>,decode=transport::decode::<_,234>,encode=transport::encode::<_,234>,max_bytes=65_536,on_error=transport::endpoint_error)]
fn reverse_storage((): ()) -> (u64, u64) {
    let host = super::runtime();
    let map = ic_db::testing::raw_map::RawMap::load(
        host.open_memory(&ic_storage::StableKey::parse(super::KEY).unwrap())
            .unwrap(),
    );
    map.range(vec![3]..vec![4])
        .fold((0, 0), |(count, bytes), entry| {
            (
                count + 1,
                bytes + (entry.key().len() + entry.value().len()) as u64,
            )
        })
}
