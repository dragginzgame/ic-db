//! Matched indexed inserts, counting writes at the supplier backing boundary.
use super::{KEY, compiled, measure, runtime_with, transport};
use ic_db::design::prelude::*;
use ic_db::{Batch, qualification::Database};
use ic_storage::{BackingIdentity, DefaultMemoryImpl, Memory, MemoryBacking, StableKey};
use std::cell::Cell;

macro_rules! log_entity {
    ($entity:ident, $key:literal $(, $policy:ident)?) => {
        #[entity(store = crate::RecordsStore, pk(field = "id" $(,$policy)?),
            index(field = "category"), fields(field(name="id", value(item(prim=$key))),
            field(name="category", value(item(prim="Nat8")))))]
        pub(super) struct $entity {}
    };
}
log_entity!(Serial32, "Nat32", auto_increment);
log_entity!(Serial64, "Nat64", auto_increment);
log_entity!(Given32, "Nat32");
log_entity!(Given64, "Nat64");
log_entity!(RandomId, "Ulid");

struct Meter(DefaultMemoryImpl);
thread_local! { static WRITES: Cell<(u64,u64)> = const { Cell::new((0,0)) }; }
impl MemoryBacking for Meter {
    fn backing_identity(&self) -> BackingIdentity {
        self.0.backing_identity()
    }
}
impl Memory for Meter {
    fn size(&self) -> u64 {
        self.0.size()
    }
    fn grow(&self, pages: u64) -> i64 {
        self.0.grow(pages)
    }
    fn read(&self, offset: u64, bytes: &mut [u8]) {
        self.0.read(offset, bytes);
    }
    fn write(&self, offset: u64, bytes: &[u8]) {
        self.0.write(offset, bytes);
        WRITES.with(|w| {
            let (calls, total) = w.get();
            w.set((calls + 1, total + bytes.len() as u64));
        });
    }
}

#[ic_platform_runtime::update(runtime = ic_platform_runtime, name = "identity_insert",
    guard = transport::admit::<222>, decode = transport::decode::<_,222>,
    encode = transport::encode::<_,222>, max_bytes=65_536,on_error=transport::endpoint_error)]
fn identity_insert((kind, ordinal, trap): (u8, u32, bool)) -> (u128, u64, (u64, u64)) {
    WRITES.set((0, 0));
    let (id, instructions) = measure(|| {
        let host = runtime_with(Meter(DefaultMemoryImpl::default()));
        let mut db = Database::open(
            host.open_memory(&StableKey::parse(KEY).unwrap()).unwrap(),
            compiled(),
        )
        .unwrap();
        let mut batch = Batch::new();
        let id = match kind {
            0 => u128::from(
                db.stage_insert(&mut batch, Serial32::insert().category(1))
                    .unwrap()
                    .id,
            ),
            1 => u128::from(
                db.stage_insert(&mut batch, Serial64::insert().category(1))
                    .unwrap()
                    .id,
            ),
            2 => u128::from(
                db.stage_insert(&mut batch, Given32::insert().id(ordinal).category(1))
                    .unwrap()
                    .id,
            ),
            3 => u128::from(
                db.stage_insert(
                    &mut batch,
                    Given64::insert().id(u64::from(ordinal)).category(1),
                )
                .unwrap()
                .id,
            ),
            4 => u128::from_be_bytes(
                db.stage_insert(&mut batch, RandomId::insert().category(1))
                    .unwrap()
                    .id
                    .to_bytes(),
            ),
            _ => panic!("unknown comparison"),
        };
        db.commit(batch).unwrap();
        assert!(!trap, "rollback after committing generated identity");
        id
    });
    (id, instructions, WRITES.get())
}

// The driver populates one entity per canister. Read actual keys outside the timed insert.
#[ic_platform_runtime::query(runtime = ic_platform_runtime, name = "identity_key_sizes",
    guard = transport::admit::<223>, decode = transport::decode::<_,223>,
    encode = transport::encode::<_,223>, max_bytes=65_536,on_error=transport::endpoint_error)]
fn identity_key_sizes((): ()) -> (u32, u32) {
    let host = super::runtime();
    let raw = ic_db::testing::raw_map::RawMap::load(
        host.open_memory(&StableKey::parse(KEY).unwrap()).unwrap(),
    );
    let size = |tag| {
        raw.range(vec![tag]..vec![tag + 1])
            .next()
            .unwrap()
            .key()
            .len() as u32
    };
    (size(2), size(3))
}
