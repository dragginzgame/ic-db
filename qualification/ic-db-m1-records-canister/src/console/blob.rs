//! Fixed Blob result shapes for the local console; the engine owns all query work.

use super::{Page, display, display_groups, display_scalar, extremum, hex};
use crate::{
    handles::Query,
    schema::BinaryObject,
    transport::{EntityFilters, PayloadFilters},
};
use ic_db::Comparison;
use ic_db::design::prelude::*;
use ic_db_cli::selector::{
    FixtureSelect::{self, Grouped, Rows, Scalar},
    Operation::*,
};

///
/// Payload
/// Carries the `Blob` value of `payload`.
///

#[record(fields(field(name = "payload", value(item(prim = "Blob", max_bytes = 1024)))))]
pub(super) struct Payload {}

///
/// Optional
/// Carries an optional `Blob` value of `optional`.
///

#[record(fields(field(name = "optional", value(opt, item(prim = "Blob", max_bytes = 32)))))]
pub(super) struct Optional {}

pub(super) fn query<'a>(
    db: &'a crate::handles::Database,
    filters: &EntityFilters,
) -> Result<Query<'a, BinaryObject>, String> {
    if filters.minimum.is_some() || filters.category.is_some() || filters.entry_id.is_some() {
        return Err("--min, --category and --entry-id do not apply to BinaryObject".into());
    }

    Ok(db.query::<BinaryObject>())
}

pub(super) fn optional_hex(value: Option<Vec<u8>>) -> String {
    value.map_or_else(|| "—".into(), |v| hex(&v))
}

pub(super) fn filter<'a, E: Entity>(
    mut query: Query<'a, E>,
    filters: &'a PayloadFilters,
) -> Result<Query<'a, E>, String> {
    for (comparison, operand) in [
        (Comparison::Ge, &filters.minimum),
        (Comparison::Le, &filters.maximum),
        (Comparison::StartsWith, &filters.prefix),
        (Comparison::EndsWith, &filters.suffix),
        (Comparison::Contains, &filters.contains),
    ] {
        if let Some(operand) = operand.as_deref() {
            if E::SCHEMA.name != "BinaryObject" {
                return Err("payload filters apply to BinaryObject".into());
            }
            query = query.filter("payload", comparison, operand);
        }
    }

    Ok(query)
}

pub(super) fn execute(
    query: Query<'_, BinaryObject>,
    select: &FixtureSelect,
    top: Option<usize>,
) -> Result<Page, String> {
    match select.as_ref() {
        Rows("payload") => super::read_record::<_, Payload>(query, top)
            .map(|p| display(p, &["payload"], |r| vec![hex(&r.payload)])),
        Rows("optional") => super::read_record::<_, Optional>(query, top)
            .map(|p| display(p, &["optional"], |r| vec![optional_hex(r.optional)])),
        Scalar(op @ (Min | Max), Some("payload")) => {
            extremum(query, op == Max, "payload", |r: Payload| hex(&r.payload))
        }
        Scalar(op @ (Min | Max), Some("optional")) => {
            extremum(query, op == Max, "optional", |r: Optional| {
                optional_hex(r.optional)
            })
        }
        Scalar(DistinctCount, Some("payload")) => query
            .count_distinct::<Payload>()
            .map(|r| display_scalar(r, "count")),
        Scalar(DistinctCount, Some("optional")) => query
            .count_distinct::<Optional>()
            .map(|r| display_scalar(r, "count")),
        Grouped("payload", Count, None) => query
            .group_count::<Payload>()
            .map(|r| display_groups(r, "payload", |k| hex(&k.payload))),
        Grouped("payload", Count, Some("optional")) => query
            .group_count_field::<Payload>("optional")
            .map(|r| display_groups(r, "payload", |k| hex(&k.payload))),
        Grouped("optional", Count, None) => query
            .group_count::<Optional>()
            .map(|r| display_groups(r, "optional", |k| optional_hex(k.optional))),
        Grouped("optional", Count, Some("optional")) => query
            .group_count_field::<Optional>("optional")
            .map(|r| display_groups(r, "optional", |k| optional_hex(k.optional))),
        _ => return Err("unsupported projection or aggregate".into()),
    }
    .map_err(super::message)
}
