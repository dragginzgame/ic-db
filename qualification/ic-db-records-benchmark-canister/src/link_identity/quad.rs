use ic_db::design::prelude::*;
use ic_db::{Database, Query};

#[entity(store=crate::RecordsStore, pk(fields=["owner","region","bucket","peer"]), index(field="status"),
    fields(field(name="owner",value(item(prim="Nat32"))),field(name="region",value(item(prim="Nat8"))),
    field(name="bucket",value(item(prim="Nat8"))),field(name="peer",value(item(prim="Nat32"))),
    field(name="status",value(item(prim="Nat8")))))]
pub(crate) struct Link {}

#[entity(store=crate::RecordsStore,pk(field="id"),
    index(fields=["owner","region","bucket","peer"],references(entity="Link")),
    fields(field(name="id",value(item(prim="Nat32"))),field(name="owner",value(item(prim="Nat32"))),
    field(name="region",value(item(prim="Nat8"))),field(name="bucket",value(item(prim="Nat8"))),
    field(name="peer",value(item(prim="Nat32")))))]
pub(crate) struct Receipt {}

fn region_bucket(peer: u32) -> (u8, u8) {
    ((peer / 8) as u8, ((peer / 4) % 2) as u8)
}

fn key(owner: u32, peer: u32) -> LinkKey {
    let (region, bucket) = region_bucket(peer);
    LinkKey {
        owner,
        region,
        bucket,
        peer,
    }
}

pub(super) fn input(_ordinal: u32, owner: u32, peer: u32) -> LinkInsert {
    let (region, bucket) = region_bucket(peer);
    Link::insert()
        .owner(owner)
        .peer(peer)
        .region(region)
        .bucket(bucket)
}

pub(super) fn lookup(db: &Database, owner: u32, peer: u32) -> Result<Option<Link>, ic_db::Error> {
    db.get::<Link>(key(owner, peer))
}

pub(super) fn for_owner(query: Query<'_, Link>, owner: u32) -> Query<'_, Link> {
    query
        .eq("owner", owner)
        .order_by(&["region", "bucket", "peer"])
}

pub(super) fn receipt(id: u32) -> Receipt {
    let LinkKey {
        owner,
        peer,
        region,
        bucket,
    } = key(id % 8, id / 8);
    Receipt {
        id,
        owner,
        peer,
        region,
        bucket,
    }
}
