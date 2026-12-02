use ic_db::design::prelude::*;
use ic_db::{Database, Query};

use super::Receipt;

#[entity(store=crate::RecordsStore,pk(field="id"),index(fields=["owner","peer"],unique),
    index(field="status"),fields(field(name="id",value(item(prim="Nat64"))),
    field(name="owner",value(item(prim="Nat32"))),field(name="peer",value(item(prim="Nat32"))),
    field(name="status",value(item(prim="Nat8")))))]
pub(crate) struct Link {}

pub(super) fn input(ordinal: u32, owner: u32, peer: u32) -> LinkInsert {
    Link::insert()
        .id(u64::from(ordinal) + 1)
        .owner(owner)
        .peer(peer)
}

pub(super) fn lookup(db: &Database, owner: u32, peer: u32) -> Result<Option<Link>, ic_db::Error> {
    db.get_unique(&LinkByOwnerAndPeer { owner, peer })
}

pub(super) fn for_owner(query: Query<'_, Link>, owner: u32) -> Query<'_, Link> {
    query.eq("owner", owner).order_asc("peer")
}

pub(super) fn receipt(id: u32) -> Receipt {
    Receipt {
        id,
        link: u64::from(id) + 1,
    }
}
