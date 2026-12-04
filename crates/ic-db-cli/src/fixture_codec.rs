//! Private local fixture messages. Each frame contains one positional Postcard value.
use serde::{Serialize, de::DeserializeOwned};

/// Method IDs shared by the fixture clients and records canister.
pub mod method {
    /// The `inspect` endpoint.
    pub const INSPECT: u64 = 1;
    /// The `schema` endpoint.
    pub const SCHEMA: u64 = 2;
    /// The `query` endpoint.
    pub const QUERY: u64 = 3;
    /// The `decimal_batch` endpoint.
    pub const DECIMAL_BATCH: u64 = 67;
    /// The `aggregate_start` endpoint.
    pub const AGGREGATE_START: u64 = 120;
    /// The `aggregate_resume` endpoint.
    pub const AGGREGATE_RESUME: u64 = 121;
    /// The `aggregate_cancel` endpoint.
    pub const AGGREGATE_CANCEL: u64 = 122;
    /// The `migration_demo` endpoint.
    pub const MIGRATION_DEMO: u64 = 142;
    /// The `cardinality` endpoint.
    pub const CARDINALITY: u64 = 148;
    /// The `browse` endpoint.
    pub const BROWSE: u64 = 151;
    /// The `rpg_schema` endpoint.
    pub const RPG_SCHEMA: u64 = 152;
    /// The `rpg_browse` endpoint.
    pub const RPG_BROWSE: u64 = 153;
    /// The `explorer_documents` endpoint.
    pub const EXPLORER_DOCUMENTS: u64 = 154;
    /// The `explorer_entry` endpoint.
    pub const EXPLORER_ENTRY: u64 = 155;
    /// The `explorer_data` endpoint.
    pub const EXPLORER_DATA: u64 = 156;
}

/// Maximum complete request or reply.
pub const MAX_BYTES: usize = 65_536;
/// One version/direction byte and the little-endian method ID.
pub const HEADER_BYTES: usize = 9;

/// The direction of a fixture call.
#[derive(Clone, Copy)]
pub enum Direction {
    /// Caller to fixture.
    Request,
    /// Fixture to caller.
    Response,
}

/// A bounded fixture protocol refusal.
pub type Error = &'static str;

/// Expected prefix for admission before copying the message body.
#[must_use]
pub fn header(method: u64, direction: Direction) -> [u8; HEADER_BYTES] {
    let mut bytes = [0; HEADER_BYTES];
    bytes[0] = match direction {
        Direction::Request => 0xd6,
        Direction::Response => 0xd7,
    };
    bytes[1..].copy_from_slice(&method.to_le_bytes());
    bytes
}

struct FrameWriter {
    bytes: Vec<u8>,
    limit: usize,
}

impl postcard::ser_flavors::Flavor for FrameWriter {
    type Output = Vec<u8>;

    fn try_extend(&mut self, buf: &[u8]) -> postcard::Result<()> {
        if buf.len() > self.limit - self.bytes.len() {
            return Err(postcard::Error::SerializeBufferFull);
        }
        self.bytes.extend_from_slice(buf);

        Ok(())
    }

    fn try_push(&mut self, byte: u8) -> postcard::Result<()> {
        self.try_extend(&[byte])
    }

    fn finalize(self) -> postcard::Result<Vec<u8>> {
        Ok(self.bytes)
    }
}

/// Encode a fixed fixture call without growing the frame beyond its allowance.
/// # Errors
/// Refuses oversized or unrepresentable messages.
pub fn encode<T: Serialize + ?Sized>(
    value: &T,
    method: u64,
    direction: Direction,
    limit: usize,
) -> Result<Vec<u8>, Error> {
    if limit < HEADER_BYTES {
        return Err("fixture frame exceeds byte allowance");
    }
    let writer = FrameWriter {
        bytes: header(method, direction).to_vec(),
        limit: limit.min(MAX_BYTES),
    };
    postcard::serialize_with_flavor(value, writer)
        .map_err(|_| "fixture encoding failed or exceeded byte allowance")
}

/// Decode exactly one complete, bounded fixture frame.
/// # Errors
/// Refuses a wrong header, invalid or incomplete typed values, and trailing data.
pub fn decode<T: DeserializeOwned>(
    bytes: &[u8],
    method: u64,
    direction: Direction,
    limit: usize,
) -> Result<T, Error> {
    if bytes.len() > limit.min(MAX_BYTES) {
        return Err("fixture frame exceeds byte allowance");
    }
    let body = bytes
        .strip_prefix(&header(method, direction))
        .ok_or("invalid fixture header")?;
    let (value, rest) = postcard::take_from_bytes(body).map_err(|_| "invalid fixture body")?;
    if !rest.is_empty() {
        return Err("trailing fixture bytes");
    }

    Ok(value)
}
