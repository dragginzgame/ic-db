use ic_db::design::prelude::*;
use ic_db::{Database, Query};

use super::Receipt;

#[entity(store=crate::RecordsStore,pk(field="id"),index(field="status"),
    fields(field(name="id",value(item(prim="Nat64"))),field(name="status",value(item(prim="Nat8")))))]
pub(crate) struct Link {}

fn packed(owner: u32, peer: u32) -> u64 {
    u64::from(owner) << 32 | u64::from(peer)
}

pub(super) fn input(_ordinal: u32, owner: u32, peer: u32) -> LinkInsert {
    Link::insert().id(packed(owner, peer))
}

pub(super) fn lookup(db: &Database, owner: u32, peer: u32) -> Result<Option<Link>, ic_db::Error> {
    db.get::<Link>(packed(owner, peer))
}

pub(super) fn for_owner(query: Query<'_, Link>, owner: u32) -> Query<'_, Link> {
    query.filter_between("id", packed(owner, 0), packed(owner, u32::MAX))
}

pub(super) fn receipt(id: u32) -> Receipt {
    Receipt {
        id,
        link: packed(id % 8, id / 8),
    }
}

pub(super) fn value(row: &Link) -> super::LinkValue {
    ((row.id >> 32) as u32, row.id as u32, row.status)
}
