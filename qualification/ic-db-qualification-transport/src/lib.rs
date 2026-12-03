//! Shared private fixture requests, codecs and Platform dispatch hooks.
#![forbid(unsafe_code)]

mod hooks;
pub mod mixed;

pub use hooks::*;
pub use ic_db_cli::browse;
pub use ic_db_cli::fixture_codec;
pub use serde_bytes::ByteBuf;

use crate::fixture_codec::{Direction, Error, MAX_BYTES};
use serde::{Serialize, de::DeserializeOwned};

/// Decoded request and the instruction meter supplied by installed dispatch.
pub type Measured<T> = (T, fn() -> u64);

/// Decode one fixture request within the selected fixture envelope.
/// # Errors
/// Returns malformed or over-budget input for the endpoint's trapping policy.
pub fn decode<T: DeserializeOwned, const ID: u64>(bytes: &[u8]) -> Result<T, Error> {
    fixture_codec::decode(bytes, ID, Direction::Request, MAX_BYTES)
}

/// Encode one fixture response before any reply append.
/// # Errors
/// Returns encoding refusal for the endpoint's trapping policy.
pub fn encode<T: Serialize, const ID: u64>(value: T) -> Result<Vec<u8>, Error> {
    // Trap after mutation so synchronous writes roll back with the message.
    fixture_codec::encode(&value, ID, Direction::Response, MAX_BYTES)
}

/// Lifecycle fixtures require exactly empty raw arguments, not a fixture frame.
/// # Errors
/// Refuses any nonempty lifecycle argument.
pub fn empty(bytes: &[u8]) -> Result<(), &'static str> {
    if bytes.is_empty() {
        Ok(())
    } else {
        Err("unexpected lifecycle arguments")
    }
}

pub use ic_db_cli::{
    ComparisonFilter, ConsolePage, DisplayPage, EntityFilters, EntityView, FieldRange, FieldView,
    FilterComparison, FixtureGroupOrder, GroupBounds, IndexView, MigrationAction, PayloadFilters,
    QueryOptions, QueryRequest, ReferenceView, RetainedPhase, RetainedProgress, RetainedResume,
    RetainedSelection, RowFilters, RowMode, SchemaResponse, Status, TypeMemberView, TypeView,
    lowercase_hex,
};
