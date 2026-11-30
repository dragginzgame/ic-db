//! Matched scalar reference writes with a top-level or embedded source.
use super::{database, measure, transport};
use ic_db::design::prelude::*;
use ic_db::{Batch, Error};

#[entity(store=crate::RecordsStore,pk(field="id"),fields(field(name="id",value(item(prim="Nat64")))))]
pub(super) struct Target {}

#[record(fields(field(name = "target", value(opt, item(prim = "Nat64")))))]
pub(super) struct Details {}

#[entity(store=crate::RecordsStore,pk(field="id"),index(field="target"),fields(
    field(name="id",value(item(prim="Nat64"))),
    field(name="target",value(opt,item(prim="Nat64")),references(entity="Target"))))]
pub(super) struct Flat {}

#[entity(store=crate::RecordsStore,pk(field="id"),index(field="details.target"),fields(
    field(name="id",value(item(prim="Nat64"))),
    field(name="details",value(item(is="Details")),references(member="target",entity="Target"))))]
pub(super) struct Nested {}

#[ic_platform_runtime::update(runtime=ic_platform_runtime,name="reference_write",
    guard=transport::admit::<227>,decode=transport::decode::<_,227>,
    encode=transport::encode::<_,227>,max_bytes=65_536,on_error=transport::endpoint_error)]
fn reference_write((nested, operation, trap): (bool, u8, bool)) -> (bool, u64) {
    measure(|| {
        let mut db = database();
        let mut batch = Batch::new();
        match operation {
            0 | 1 => {
                if operation == 1 {
                    batch.insert_input(Target::insert().id(10)).unwrap();
                }
                if nested {
                    batch
                        .insert_input(Nested::insert().id(1).details(Details { target: Some(10) }))
                        .unwrap();
                } else {
                    batch
                        .insert_input(Flat::insert().id(1).target(Some(10)))
                        .unwrap();
                }
            }
            2 => batch.delete::<Target>(10).unwrap(),
            3 | 4 => {
                let target = if operation == 3 {
                    batch.insert_input(Target::insert().id(20)).unwrap();
                    batch.delete::<Target>(10).unwrap();
                    Some(20)
                } else {
                    batch.delete::<Target>(20).unwrap();
                    None
                };
                if nested {
                    batch
                        .replace(&Nested {
                            id: 1,
                            details: Details { target },
                        })
                        .unwrap();
                } else {
                    batch.replace(&Flat { id: 1, target }).unwrap();
                }
            }
            _ => panic!("unknown reference operation"),
        }
        match db.commit(batch) {
            Ok(()) => {
                assert!(!trap, "trap after reference write");
                true
            }
            Err(Error::ReferenceViolation) => false,
            Err(error) => panic!("unexpected write error {error:?}"),
        }
    })
}
