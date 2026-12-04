//! Local Explorer adapter for the two synthetic, fully visible fixture stores.
use crate::transport::{
    browse::{Cell, Page, Request},
    lowercase_hex,
};
use ic_db::{BrowseEntity, BrowseFrom, BrowseValue, FieldType, IndexValue, QueryCursor, TypeBody};
use ic_db_cli::fixture_codec::method;

#[ic_platform_runtime::query(runtime=ic_platform_runtime,name="explorer_data",guard=crate::transport::admit::<{ method::EXPLORER_DATA }>,decode=crate::transport::decode::<_,{ method::EXPLORER_DATA }>,encode=crate::transport::encode::<_,{ method::EXPLORER_DATA }>,max_bytes=65_536,on_error=crate::transport::endpoint_error)]
fn explorer_data(req: Request) -> Result<Page, String> {
    if req.rows == 0
        || req.rows > 32
        || req.bytes == 0
        || req.bytes > 4096
        || (req.after.is_some() && req.key.is_some())
    {
        return Err("Invalid browse limits or position".into());
    }
    let db = match req.store.as_str() {
        "RecordsStore" => crate::open(&crate::runtime()),
        "RpgStore" => crate::rpg::open(),
        _ => return Err("Unknown entity".into()),
    };
    let entity = db
        .schema()
        .entities()
        .iter()
        .find(|e| e.name == req.entity)
        .ok_or("Unknown entity")?;
    let fields = entity.fields.iter().map(|f| f.name).collect::<Vec<_>>();
    let policy = [BrowseEntity {
        entity: entity.name,
        fields: &fields,
    }];
    let after = req
        .after
        .as_deref()
        .map(QueryCursor::from_bytes)
        .transpose()
        .map_err(super::message)?;
    let keys;
    let start = if let Some(parts) = req.key {
        if parts.len() != entity.primary_key.len() {
            return Err("Invalid primary key".into());
        }
        keys = entity
            .primary_key
            .iter()
            .zip(parts)
            .map(|(name, text)| {
                let field = entity
                    .fields
                    .iter()
                    .find(|f| f.name == *name)
                    .ok_or("Invalid key field")?;
                key(field.value, &text)
            })
            .collect::<Result<Vec<_>, _>>()?;
        BrowseFrom::Key(&keys)
    } else {
        BrowseFrom::After(after.as_ref())
    };
    let page = db
        .browse_page(
            &policy,
            entity.name,
            start,
            req.rows.into(),
            req.bytes.into(),
        )
        .map_err(super::message)?;
    let rows = page
        .rows()
        .map(|row| {
            row.map_err(super::message)?
                .into_iter()
                .zip(page.columns())
                .map(|(v, f)| cell(v, f.value))
                .collect()
        })
        .collect::<Result<_, _>>()?;
    Ok(Page {
        rows,
        columns: page.columns().iter().map(|f| f.name.to_owned()).collect(),
        fingerprint: lowercase_hex(&page.fingerprint, ""),
        next: page.next.map(|c| c.to_bytes()),
    })
}

fn key(ty: FieldType, text: &str) -> Result<IndexValue<'static>, String> {
    if matches!(ty, FieldType::Subaccount) {
        let bytes = ic_db_cli::decode_hex(text, 32)
            .and_then(|bytes| bytes.try_into().ok())
            .ok_or("Invalid subaccount")?;

        return Ok(IndexValue::Subaccount(bytes));
    }

    macro_rules! parse {
        ($($t:ident),*) => {
            match ty {
                $(FieldType::$t => text.parse().map(IndexValue::$t).map_err(|_| "Invalid primary key".to_owned()),)*
                _ => Err("Unsupported primary key".into()),
            }
        };
    }
    parse!(
        Int8, Int16, Int32, Int64, Int128, Nat8, Nat16, Nat32, Nat64, Nat128, U256, Principal,
        Account, Ulid
    )
}
fn cell(v: BrowseValue<'_>, mut ty: FieldType) -> Result<Cell, String> {
    while let FieldType::Named(link) = ty {
        if let TypeBody::Wrapped(inner) = (link.definition)().body {
            ty = inner;
        } else {
            break;
        }
    }
    let named = if let FieldType::Named(link) = ty {
        Some(&(link.definition)().body)
    } else {
        None
    };
    let mismatch = || "Invalid fixture value type".to_owned();
    Ok(match v {
        BrowseValue::Truncated => Cell::Truncated,
        BrowseValue::Scalar(IndexValue::Absent) => Cell::Absent,
        BrowseValue::Scalar(value) => Cell::Scalar(scalar(value)?),
        BrowseValue::Sequence(items) => {
            let item = match (ty, named) {
                (FieldType::List { item, .. }, _) => *item,
                (_, Some(TypeBody::Set { item, .. })) => *item,
                _ => return Err(mismatch()),
            };
            Cell::Sequence(
                items
                    .into_iter()
                    .map(|v| cell(v, item))
                    .collect::<Result<_, _>>()?,
            )
        }
        BrowseValue::Map(items) => {
            let Some(TypeBody::Map { key, value, .. }) = named else {
                return Err(mismatch());
            };
            Cell::Map(
                items
                    .into_iter()
                    .map(|(k, v)| Ok((cell(k, *key)?, cell(v, value.value)?)))
                    .collect::<Result<_, String>>()?,
            )
        }
        BrowseValue::Record(items) => {
            let Some(TypeBody::Record(fields)) = named else {
                return Err(mismatch());
            };
            Cell::Record(
                items
                    .into_iter()
                    .zip(*fields)
                    .map(|(v, f)| Ok((f.name.into(), cell(v, f.value)?)))
                    .collect::<Result<_, String>>()?,
            )
        }
        BrowseValue::Variant(name, payload) => {
            let Some(TypeBody::Enum(variants)) = named else {
                return Err(mismatch());
            };
            let payload = payload
                .map(|v| {
                    let p = variants
                        .iter()
                        .find(|a| a.name == name)
                        .and_then(|a| a.payload)
                        .ok_or_else(mismatch)?;
                    cell(*v, p.value).map(Box::new)
                })
                .transpose()?;
            Cell::Variant(name.into(), payload)
        }
        _ => return Err(mismatch()),
    })
}
fn scalar(value: IndexValue<'_>) -> Result<String, String> {
    macro_rules! render {($($t:ident),*)=>{match value {
        $(IndexValue::$t(v)=>v.to_string(),)*
        IndexValue::Blob(v)=>lowercase_hex(v,"0x"), IndexValue::Subaccount(v)=>lowercase_hex(&v,""),
        IndexValue::Timestamp(v)=>v.as_millis().to_string(),IndexValue::Duration(v)=>v.as_millis().to_string(),
        _=>return Err("Unsupported scalar".into()),
    }}}
    Ok(render!(
        Int8, Int16, Int32, Int64, Int128, Nat8, Nat16, Nat32, Nat64, Nat128, U256, Date,
        Principal, Account, Ulid, Decimal, Float32, Float64, Text, Bool
    ))
}
