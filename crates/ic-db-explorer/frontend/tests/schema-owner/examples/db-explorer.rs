//! Browse every store compiled by this schema owner.
use ic_db::CompiledCanister;
use ic_db_schema_owner_producer::model::{Hub, Shard};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    ic_db_explorer::show(&[("Hub", Hub::STORES), ("Shard", Shard::STORES)])
}
