use ic_db::design::prelude::*;
use ic_db::{Database, Query};

#[entity(store=crate::RecordsStore,pk(fields=["owner","peer"]),index(field="status"),
    fields(field(name="owner",value(item(prim="Nat32"))),field(name="peer",value(item(prim="Nat32"))),
    field(name="status",value(item(prim="Nat8")))))]
pub(crate) struct Link {}

#[entity(store=crate::RecordsStore,pk(field="id"),index(fields=["owner","peer"],references(entity="Link")),
    fields(field(name="id",value(item(prim="Nat32"))),field(name="owner",value(item(prim="Nat32"))),
    field(name="peer",value(item(prim="Nat32")))))]
pub(crate) struct Receipt {}

pub(super) fn input(_ordinal: u32, owner: u32, peer: u32) -> LinkInsert {
    Link::insert().owner(owner).peer(peer)
}

pub(super) fn lookup(db: &Database, owner: u32, peer: u32) -> Result<Option<Link>, ic_db::Error> {
    db.get::<Link>(LinkKey { owner, peer })
}

pub(super) fn for_owner(query: Query<'_, Link>, owner: u32) -> Query<'_, Link> {
    query.eq("owner", owner).order_asc("peer")
}

pub(super) fn receipt(id: u32) -> Receipt {
    Receipt {
        id,
        owner: id % 8,
        peer: id / 8,
    }
}
