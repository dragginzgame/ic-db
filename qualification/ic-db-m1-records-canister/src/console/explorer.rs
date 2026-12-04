//! Full-row pagination for the read-only qualification Explorer.
use super::{Page, display, hex, message};
use crate::{open, runtime, schema};
use ic_db_cli::fixture_codec::method;

macro_rules! cell {
    (text, $v:expr) => {
        $v.to_string()
    };
    (blob, $v:expr) => {
        hex(&$v)
    };
    (debug, $v:expr) => {
        format!("{:?}", $v)
    };
    (duration, $v:expr) => {
        $v.as_millis().to_string()
    };
    (maybe_duration, $v:expr) => {
        super::optional($v.map(ic_db::Duration::as_millis))
    };
    (maybe_text, $v:expr) => {
        super::optional($v)
    };
    (maybe_blob, $v:expr) => {
        $v.map_or_else(|| "—".into(), |v| hex(&v))
    };
    (maybe_debug, $v:expr) => {
        $v.map_or_else(|| "—".into(), |v| format!("{v:?}"))
    };
}

// browse
// Read one bounded entity page in primary-key order.
// guard  : validates the private fixture request frame.
// limits : 64 KiB request and reply.
#[ic_platform_runtime::query(
    runtime = ic_platform_runtime,
    name = "browse",
    guard = crate::transport::admit::<{ method::BROWSE }>,
    decode = crate::transport::decode::<_, { method::BROWSE }>,
    encode = crate::transport::encode::<_, { method::BROWSE }>,
    max_bytes = 65_536,
    on_error = crate::transport::endpoint_error
)]
fn browse((entity, after): (String, Option<Vec<u8>>)) -> Result<Page, String> {
    let cursor = crate::queries::decode_cursor(after.as_deref()).map_err(message)?;
    let host = runtime();
    let db = open(&host);
    macro_rules! entities {
        ($($name:ident { $($field:ident: $format:ident),+ }),+ $(,)?) => {
            match entity.as_str() {
                $(stringify!($name) => {
                    let page = db.query::<schema::$name>().after(cursor.as_ref())
                        .limit(2).work_limit(32).test_output_limit(16384).fetch().map_err(message)?;
                    Ok(display(page, &[$(stringify!($field)),+], |row| vec![$(cell!($format, row.$field)),+]))
                }),+,
                _ => Err(format!("Unknown fixture entity {entity}")),
            }
        };
    }
    entities! {
        Entry { id: text, category: text, amount: text },
        Document { id: text, entry_id: text, title: text, note: maybe_text, published: text, score: text, previous_score: maybe_text, priority: maybe_text },
        WideNumbers { id: text, signed: text, unsigned: text, optional_signed: maybe_text, optional_unsigned: maybe_text },
        BinaryObject { id: text, payload: blob, optional: maybe_blob },
        NarrowNumbers { id: text, signed8: text, signed16: text, signed32: text, unsigned8: text, unsigned16: text, unsigned32: text, optional_signed8: maybe_text, optional_signed16: maybe_text, optional_signed32: maybe_text, optional_unsigned8: maybe_text, optional_unsigned16: maybe_text, optional_unsigned32: maybe_text },
        IdentityRow { id: text, owner: text, optional: maybe_text },
        OptionalLink { id: text, next: maybe_text },
        EnumRow { id: text, state: debug, previous: maybe_debug },
        EnumCollectionsRow { id: text, counts: debug, states: debug },
        NestedRow { id: text, meta: maybe_debug, payload: debug },
        ListRow { id: text, labels: maybe_debug, numbers: debug, trees: debug },
        SetRow { id: text, scores: debug },
        MapRow { id: text, values: debug },
        MapTreeRow { id: text, tree: debug },
        BigNumbers { id: text, maybe: maybe_debug, value: debug, zone: text },
        FloatRow { id: text, maybe: maybe_text, small: text, value: text, zone: text },
        AccountRow { id: text, maybe: maybe_debug, sub: debug, value: debug, zone: text },
        UlidRow { id: text, maybe: maybe_text, value: text, zone: text },
        DateRow { id: text, maybe: maybe_text, value: text, zone: text },
        TimeRow { delay: maybe_duration, duration: duration, id: text, maybe: maybe_text, timestamp: text, zone: text },
        DecimalRow { id: text, maybe: maybe_text, value: text, zone: text },
        KeyRow { id: text, owner: maybe_text, value: text },
        Numbered { id: text, target: maybe_text },
        SignedKey { id: text, peer: maybe_debug, rank: text },
        WideKey { id: debug, peer: maybe_text, rank: text },
        DefaultRow { id: text, count: text, enabled: text, label: maybe_text, empty: blob, payload: maybe_blob },
        ManagedRow { id: text, body: text, created: text, updated: text },
        PrincipalKey { id: text, next: maybe_text, rank: text },
        AccountKey { id: debug, peer: maybe_debug, rank: text },
        SubaccountKey { id: debug, peer: maybe_debug, rank: text },
        EnvelopeRow { id: text, a: text, b: text, c: text, d: text, padding: blob },
    }
}
