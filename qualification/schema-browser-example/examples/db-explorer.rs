//! Browse every store compiled by this schema owner.
use accounts::model::{Hub, Shard};
use ic_db::CompiledCanister;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    ic_db_explorer::show(&[("Hub", Hub::STORES), ("Shard", Shard::STORES)])
}
