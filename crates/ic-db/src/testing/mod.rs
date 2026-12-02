//! Test fixtures and physical storage inspection for the `test-support` feature.

#[cfg(not(target_arch = "wasm32"))]
mod fixture;
#[cfg(not(target_arch = "wasm32"))]
pub use fixture::{Fixture, FixtureCanister, FixtureStore};

pub mod raw_map;
