//! Compare scalar, packed and native composite schemas for a pair of Nat32 identifiers.
use super::{database, measure, transport};
#[cfg(not(feature = "native-link"))]
use ic_db::design::prelude::*;
use ic_db::{Batch, QueryCursor};

#[cfg_attr(feature = "quad-link", path = "link_identity/quad.rs")]
#[cfg_attr(
    all(feature = "native-link", not(feature = "quad-link")),
    path = "link_identity/pair.rs"
)]
#[cfg_attr(
    all(feature = "packed-link", not(feature = "native-link")),
    path = "link_identity/packed.rs"
)]
#[cfg_attr(
    not(any(feature = "packed-link", feature = "native-link")),
    path = "link_identity/surrogate.rs"
)]
mod layout;

pub(crate) use layout::Link;
#[cfg(feature = "native-link")]
pub(crate) use layout::Receipt;
#[cfg(not(feature = "native-link"))]
#[entity(store=crate::RecordsStore,pk(field="id"),index(field="link"),
    fields(field(name="id",value(item(prim="Nat32"))),field(name="link",value(item(prim="Nat64")),references(entity="Link"))))]
pub(crate) struct Receipt {}

type LinkValue = (u32, u32, u8);
#[cfg(all(feature = "packed-link", not(feature = "native-link")))]
use layout::value;
#[cfg(any(feature = "native-link", not(feature = "packed-link")))]
fn value(row: &Link) -> LinkValue {
    (row.owner, row.peer, row.status)
}

#[ic_platform_runtime::update(runtime=ic_platform_runtime,name="link_insert",guard=transport::admit::<228>,decode=transport::decode::<_,228>,encode=transport::encode::<_,228>,max_bytes=65_536,on_error=transport::endpoint_error)]
fn link_insert((first, count): (u32, u32)) -> u64 {
    measure(|| {
        let mut db = database();
        let mut batch = Batch::new();
        for ordinal in first..first + count {
            let (owner, peer) = (ordinal % 8, ordinal / 8);
            let input = layout::input(ordinal, owner, peer).status((ordinal % 3) as u8);
            batch.insert_input(input).unwrap();
        }
        db.commit(batch).unwrap();
    })
    .1
}

#[ic_platform_runtime::query(runtime=ic_platform_runtime,name="link_lookup",guard=transport::admit::<229>,decode=transport::decode::<_,229>,encode=transport::encode::<_,229>,max_bytes=65_536,on_error=transport::endpoint_error)]
fn link_lookup((owner, peer): (u32, u32)) -> (Option<LinkValue>, u64) {
    measure(|| {
        let db = database();
        layout::lookup(&db, owner, peer)
            .unwrap()
            .as_ref()
            .map(value)
    })
}

type LinkPage = (Vec<LinkValue>, Option<Vec<u8>>);
#[ic_platform_runtime::query(runtime=ic_platform_runtime,name="link_page",guard=transport::admit::<230>,decode=transport::decode::<_,230>,encode=transport::encode::<_,230>,max_bytes=65_536,on_error=transport::endpoint_error)]
fn link_page((owner, after): (u32, Option<Vec<u8>>)) -> (LinkPage, u64) {
    measure(|| {
        let db = database();
        let cursor = after
            .as_deref()
            .map(QueryCursor::from_bytes)
            .transpose()
            .unwrap();
        let query = db.query::<Link>().limit(5).after(cursor.as_ref());
        let page = layout::for_owner(query, owner).fetch().unwrap();
        (
            page.rows.iter().map(value).collect(),
            page.next.map(|c| c.to_bytes()),
        )
    })
}

#[ic_platform_runtime::query(runtime=ic_platform_runtime,name="link_storage",guard=transport::admit::<231>,decode=transport::decode::<_,231>,encode=transport::encode::<_,231>,max_bytes=65_536,on_error=transport::endpoint_error)]
fn link_storage((): ()) -> [(u64, u64); 2] {
    let host = super::runtime();
    let db = crate::raw_map::RawMap::load(
        host.open_memory(&ic_storage::StableKey::parse(super::KEY).unwrap())
            .unwrap(),
    );
    [2, 3].map(|tag| {
        db.range(vec![tag]..vec![tag + 1])
            .fold((0, 0), |(n, bytes), e| {
                (n + 1, bytes + (e.key().len() + e.value().len()) as u64)
            })
    })
}

#[ic_platform_runtime::update(runtime=ic_platform_runtime,name="link_receipts",guard=transport::admit::<232>,decode=transport::decode::<_,232>,encode=transport::encode::<_,232>,max_bytes=65_536,on_error=transport::endpoint_error)]
fn link_receipts(first: u32) -> u64 {
    measure(|| {
        let mut db = database();
        let mut batch = Batch::new();
        for id in first..first + 32 {
            batch.insert(&layout::receipt(id)).unwrap();
        }
        db.commit(batch).unwrap();
    })
    .1
}
