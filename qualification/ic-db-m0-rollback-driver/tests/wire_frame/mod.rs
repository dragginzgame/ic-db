//! Bounded request and response frames for installed fixture calls.

use ic_db_cli::fixture_codec::{self, Direction, MAX_BYTES};
use serde::{Serialize, de::DeserializeOwned};

pub(crate) fn request<T: Serialize>(method: u64, value: &T) -> Vec<u8> {
    fixture_codec::encode(value, method, Direction::Request, MAX_BYTES).unwrap()
}

pub(crate) fn response<T: DeserializeOwned>(method: u64, bytes: &[u8]) -> T {
    fixture_codec::decode(bytes, method, Direction::Response, MAX_BYTES).unwrap()
}
