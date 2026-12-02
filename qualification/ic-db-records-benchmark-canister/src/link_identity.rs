//! Compare scalar, packed and native composite schemas for a pair of Nat32 identifiers.
use super::{database, measure, transport};
use ic_db::design::prelude::*;
use ic_db::{Batch, QueryCursor};

#[cfg(not(any(feature = "native-link", feature = "packed-link")))]
#[entity(store=crate::RecordsStore,pk(field="id"),index(fields=["owner","peer"],unique),
    index(field="status"),fields(field(name="id",value(item(prim="Nat64"))),
    field(name="owner",value(item(prim="Nat32"))),field(name="peer",value(item(prim="Nat32"))),
    field(name="status",value(item(prim="Nat8")))))]
pub(super) struct Link {}

#[cfg(all(feature = "native-link", not(feature = "quad-link")))]
#[entity(store=crate::RecordsStore,pk(fields=["owner","peer"]),index(field="status"),
    fields(field(name="owner",value(item(prim="Nat32"))),field(name="peer",value(item(prim="Nat32"))),
    field(name="status",value(item(prim="Nat8")))))]
pub(super) struct Link {}

#[cfg(all(feature = "native-link", not(feature = "quad-link")))]
#[entity(store=crate::RecordsStore,pk(field="id"),index(fields=["owner","peer"],references(entity="Link")),
    fields(field(name="id",value(item(prim="Nat32"))),field(name="owner",value(item(prim="Nat32"))),
    field(name="peer",value(item(prim="Nat32")))))]
pub(super) struct Receipt {}

#[cfg(feature = "quad-link")]
#[entity(store=crate::RecordsStore, pk(fields=["owner","region","bucket","peer"]), index(field="status"),
    fields(field(name="owner",value(item(prim="Nat32"))),field(name="region",value(item(prim="Nat8"))),
    field(name="bucket",value(item(prim="Nat8"))),field(name="peer",value(item(prim="Nat32"))),
    field(name="status",value(item(prim="Nat8")))))]
pub(super) struct Link {}

#[cfg(feature = "quad-link")]
#[entity(store=crate::RecordsStore,pk(field="id"),
    index(fields=["owner","region","bucket","peer"],references(entity="Link")),
    fields(field(name="id",value(item(prim="Nat32"))),field(name="owner",value(item(prim="Nat32"))),
    field(name="region",value(item(prim="Nat8"))),field(name="bucket",value(item(prim="Nat8"))),
    field(name="peer",value(item(prim="Nat32")))))]
pub(super) struct Receipt {}

#[cfg(feature = "quad-link")]
fn region_bucket(peer: u32) -> (u8, u8) {
    ((peer / 8) as u8, ((peer / 4) % 2) as u8)
}

#[cfg(not(feature = "native-link"))]
#[entity(store=crate::RecordsStore,pk(field="id"),index(field="link"),
    fields(field(name="id",value(item(prim="Nat32"))),field(name="link",value(item(prim="Nat64")),references(entity="Link"))))]
pub(super) struct Receipt {}

#[cfg(all(feature = "packed-link", not(feature = "native-link")))]
#[entity(store=crate::RecordsStore,pk(field="id"),index(field="status"),
    fields(field(name="id",value(item(prim="Nat64"))),field(name="status",value(item(prim="Nat8")))))]
pub(super) struct Link {}

#[cfg(all(feature = "packed-link", not(feature = "native-link")))]
fn packed(owner: u32, peer: u32) -> u64 {
    u64::from(owner) << 32 | u64::from(peer)
}

type LinkValue = (u32, u32, u8);
fn value(row: &Link) -> LinkValue {
    #[cfg(all(feature = "packed-link", not(feature = "native-link")))]
    let pair = ((row.id >> 32) as u32, row.id as u32);
    #[cfg(any(feature = "native-link", not(feature = "packed-link")))]
    let pair = (row.owner, row.peer);
    (pair.0, pair.1, row.status)
}

#[ic_platform_runtime::update(runtime=ic_platform_runtime,name="link_insert",guard=transport::admit::<228>,decode=transport::decode::<_,228>,encode=transport::encode::<_,228>,max_bytes=65_536,on_error=transport::endpoint_error)]
fn link_insert((first, count): (u32, u32)) -> u64 {
    measure(|| {
        let mut db = database();
        let mut batch = Batch::new();
        for ordinal in first..first + count {
            let (owner, peer) = (ordinal % 8, ordinal / 8);
            let input = Link::insert().status((ordinal % 3) as u8);
            #[cfg(all(feature = "packed-link", not(feature = "native-link")))]
            let input = input.id(packed(owner, peer));
            #[cfg(feature = "native-link")]
            let input = input.owner(owner).peer(peer);
            #[cfg(not(any(feature = "packed-link", feature = "native-link")))]
            let input = input.id(u64::from(ordinal) + 1).owner(owner).peer(peer);
            #[cfg(feature = "quad-link")]
            let input = {
                let (region, bucket) = region_bucket(peer);
                input.region(region).bucket(bucket)
            };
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
        #[cfg(all(feature = "packed-link", not(feature = "native-link")))]
        let row = db.get::<Link>(packed(owner, peer));
        #[cfg(feature = "native-link")]
        let row = db.get::<Link>(LinkKey {
            owner,
            peer,
            #[cfg(feature = "quad-link")]
            region: region_bucket(peer).0,
            #[cfg(feature = "quad-link")]
            bucket: region_bucket(peer).1,
        });
        #[cfg(not(any(feature = "packed-link", feature = "native-link")))]
        let row = db.get_unique(&LinkByOwnerAndPeer { owner, peer });
        row.unwrap().as_ref().map(value)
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
        #[cfg(all(feature = "packed-link", not(feature = "native-link")))]
        let query = query.filter_between("id", packed(owner, 0), packed(owner, u32::MAX));
        #[cfg(feature = "quad-link")]
        let query = query
            .eq("owner", owner)
            .order_by(&["region", "bucket", "peer"]);
        #[cfg(all(
            not(feature = "quad-link"),
            any(feature = "native-link", not(feature = "packed-link"))
        ))]
        let query = query.eq("owner", owner).order_asc("peer");
        let page = query.fetch().unwrap();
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
            #[cfg(feature = "native-link")]
            let row = Receipt {
                id,
                owner: id % 8,
                peer: id / 8,
                #[cfg(feature = "quad-link")]
                region: region_bucket(id / 8).0,
                #[cfg(feature = "quad-link")]
                bucket: region_bucket(id / 8).1,
            };
            #[cfg(all(feature = "packed-link", not(feature = "native-link")))]
            let row = Receipt {
                id,
                link: packed(id % 8, id / 8),
            };
            #[cfg(not(any(feature = "packed-link", feature = "native-link")))]
            let row = Receipt {
                id,
                link: u64::from(id) + 1,
            };
            batch.insert(&row).unwrap();
        }
        db.commit(batch).unwrap();
    })
    .1
}
