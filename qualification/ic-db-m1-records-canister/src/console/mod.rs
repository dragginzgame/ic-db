//! Private console adapter: fixed typed entities, fluent execution, display-only mapping.

mod blob;
#[cfg(feature = "explorer")]
mod data;
#[cfg(feature = "explorer")]
mod explorer;
#[cfg(feature = "retained-console")]
pub(crate) mod migration;
#[cfg(feature = "retained-console")]
mod retained;
#[cfg(all(test, feature = "retained-console"))]
mod tests;

use crate::{
    handles::Query,
    open,
    queries::{IdOnly, Summary as EntrySummary},
    runtime,
    schema::{DecimalRow, Document, Entry},
    transport::{
        ConsolePage as Page, DisplayPage, EntityFilters, FieldRange, FilterComparison,
        QueryRequest, RowFilters,
    },
};
use ic_db::design::prelude::*;
use ic_db::{
    Aggregate, Comparison, Error, GroupCount, GroupOrder, GroupValue, QueryCursor, QueryPage,
    SortDirection, SummaryMeasure,
};
use ic_db_cli::selector::{
    FixtureSelect::{self, Grouped, Rows, Scalar},
    Operation::*,
};

// cardinality
// Read the maintained row count for the named entity.
// guard  : validates the request frame for method 148.
// limits : 64 KiB request, 64 KiB reply.
#[ic_platform_runtime::query(
    runtime = ic_platform_runtime,
    name = "cardinality",
    guard = crate::transport::admit::<148>,
    decode = crate::transport::decode::<_, 148>,
    encode = crate::transport::encode::<_, 148>,
    max_bytes = 65_536,
    on_error = crate::transport::endpoint_error
)]
#[expect(
    clippy::needless_pass_by_value,
    reason = "Platform entrypoints receive an owned decoded request"
)]
fn cardinality(entity: String) -> Result<u64, String> {
    let host = runtime();
    let db = open(&host);

    db.cardinality_by_name(&entity)
        .map_err(|error| match error {
            Error::UnknownEntity => "Unknown entity. Use db entities to list entities.".into(),
            other => message(other),
        })
}

// Measure the exact console path, including open/admission/result formatting.
// An update permits complete-call cycle accounting; the driver verifies that
// both successful and refused reads preserve the backing bytes.

// measured_query
// Execute a console query and report its instruction count.
// guard  : validates the request frame for method 147.
// limits : 64 KiB request, 64 KiB reply.
#[cfg(feature = "query-measurements")]
#[ic_platform_runtime::update(
    runtime = ic_platform_runtime,
    name = "measured_query",
    guard = crate::transport::admit::<147>,
    decode = crate::transport::decode_measured::<_, 147>,
    encode = crate::transport::encode::<_, 147>,
    max_bytes = 65_536,
    on_error = crate::transport::endpoint_error
)]
fn measured_query(
    (request, counter): crate::transport::Measured<QueryRequest>,
) -> (Result<Page, String>, u64) {
    let start = counter();
    let result = query(request);

    (result, counter() - start)
}

// query
// Read the requested bounded result from the local fixture.
// guard  : validates the request frame for method 3.
// limits : 64 KiB request, 64 KiB reply.
#[ic_platform_runtime::query(
    runtime = ic_platform_runtime,
    name = "query",
    guard = crate::transport::admit::<3>,
    decode = crate::transport::decode::<_, 3>,
    encode = crate::transport::encode::<_, 3>,
    max_bytes = 65_536,
    on_error = crate::transport::endpoint_error
)]
#[expect(
    clippy::needless_pass_by_value,
    reason = "Platform entrypoints receive an owned decoded request"
)]
fn query(request: QueryRequest) -> Result<Page, String> {
    let parsed = ParsedQuery {
        cursor: crate::queries::decode_cursor(request.cursor.as_deref()).map_err(message)?,
        order: parse_order(&request.order)?,
        request: &request,
    };
    let host = runtime();
    let db = open(&host);
    let entity_filters = &request.entity_filters;

    match request.entity.as_str() {
        "Entry" => parsed.execute(
            entry_query(&db, entity_filters)?,
            &["id", "category", "amount"],
            |r| {
                vec![
                    r.id.to_string(),
                    r.category.to_string(),
                    r.amount.to_string(),
                ]
            },
            entry_selection,
        ),
        "Document" => parsed.execute(
            document_query(&db, entity_filters)?,
            &[
                "id",
                "entry_id",
                "title",
                "note",
                "published",
                "score",
                "previous_score",
                "priority",
            ],
            |r| {
                vec![
                    r.id.to_string(),
                    r.entry_id.to_string(),
                    r.title,
                    r.note.unwrap_or_else(|| "—".into()),
                    r.published.to_string(),
                    r.score.to_string(),
                    optional(r.previous_score),
                    optional(r.priority),
                ]
            },
            document_selection,
        ),
        "DecimalRow" => parsed.execute(
            decimal_query(&db, entity_filters)?,
            &["id", "zone", "value", "maybe"],
            |r| {
                vec![
                    r.id.to_string(),
                    r.zone.to_string(),
                    r.value.to_string(),
                    optional(r.maybe),
                ]
            },
            decimal_selection,
        ),
        "BinaryObject" => parsed.execute(
            blob::query(&db, entity_filters)?,
            &["id", "payload", "optional"],
            |r| {
                vec![
                    r.id.to_string(),
                    hex(&r.payload),
                    blob::optional_hex(r.optional),
                ]
            },
            blob::execute,
        ),
        _ => Err(
            "query supports Entry, Document, DecimalRow and BinaryObject in this fixture".into(),
        ),
    }
}

pub(super) fn hex(bytes: &[u8]) -> String {
    ic_db_qualification_transport::lowercase_hex(bytes, "0x")
}

///
/// CategoryOnly
/// Carries the `Nat64` value of `category`.
///

#[record(fields(field(name = "category", value(item(prim = "Nat64")))))]
struct CategoryOnly {}

///
/// AmountOnly
/// Carries the `Nat64` value of `amount`.
///

#[record(fields(field(name = "amount", value(item(prim = "Nat64")))))]
struct AmountOnly {}

///
/// TitleOnly
/// Carries the `Text` value of `title`.
///

#[record(fields(field(name = "title", value(item(prim = "Text", max_bytes = 32)))))]
struct TitleOnly {}

///
/// NoteOnly
/// Carries an optional `Text` value of `note`.
///

#[record(fields(field(name = "note", value(opt, item(prim = "Text", max_bytes = 64)))))]
pub(super) struct NoteOnly {}

///
/// PriorityOnly
/// Carries an optional `Nat64` value of `priority`.
///

#[record(fields(field(name = "priority", value(opt, item(prim = "Nat64")))))]
struct PriorityOnly {}

///
/// EntryIdOnly
/// Carries the `Nat64` value of `entry_id`.
///

#[record(fields(field(name = "entry_id", value(item(prim = "Nat64")))))]
struct EntryIdOnly {}

///
/// TotalAmount
/// Carries the `Nat128` value of `amount`.
///

#[record(fields(field(name = "amount", value(item(prim = "Nat128")))))]
struct TotalAmount {}

///
/// AverageAmount
/// Carries the `Decimal` value of `amount`.
///

#[record(fields(field(name = "amount", value(item(prim = "Decimal", scale = 2)))))]
struct AverageAmount {}

///
/// TotalPriority
/// Carries an optional `Nat128` value of `priority`.
///

#[record(fields(field(name = "priority", value(opt, item(prim = "Nat128")))))]
struct TotalPriority {}

///
/// TotalScore
/// Carries the `Int128` value of `score`.
///

#[record(fields(field(name = "score", value(item(prim = "Int128")))))]
struct TotalScore {}

///
/// TotalDecimal
/// Carries the `Decimal` value of `value`.
///

#[record(fields(field(name = "value", value(item(prim = "Decimal", scale = 2)))))]
struct TotalDecimal {}

///
/// OptionalDecimal
/// Carries an optional `Decimal` value of `maybe`.
///

#[record(fields(field(name = "maybe", value(opt, item(prim = "Decimal", scale = 2)))))]
struct OptionalDecimal {}

///
/// ZoneOnly
/// Carries the `Bool` value of `zone`.
///

#[record(fields(field(name = "zone", value(item(prim = "Bool")))))]
struct ZoneOnly {}

fn filter_rows<'a, E: Entity>(
    query: Query<'a, E>,
    filters: &'a RowFilters,
) -> Result<Query<'a, E>, String> {
    let RowFilters {
        payload,
        compare,
        between_fields,
        not_between_fields,
        text,
        boolean,
        present,
        absent,
        length,
    } = filters;
    let mut query = blob::filter(query, payload)?;
    if let Some(field) = present {
        query = query.filter_present(field);
    }
    if let Some(field) = absent {
        query = query.filter_absent(field);
    }
    if let Some(filter) = compare {
        query = query.filter_fields(&filter.field, comparison(filter.op), &filter.operand);
    }
    if let Some(FieldRange {
        field,
        lower,
        upper,
    }) = between_fields
    {
        query = query
            .filter_fields(field, Comparison::Ge, lower)
            .filter_fields(field, Comparison::Le, upper);
    }
    if let Some(FieldRange {
        field,
        lower,
        upper,
    }) = not_between_fields
    {
        query = query.filter_any(&[
            (field, Comparison::Lt, ic_db::QueryOperand::Field(lower)),
            (field, Comparison::Gt, ic_db::QueryOperand::Field(upper)),
        ]);
    }
    if let Some((field, value)) = boolean {
        query = query.filter(field, Comparison::Eq, *value);
    }
    if let Some(filter) = text {
        query = query.filter(
            &filter.field,
            comparison(filter.op),
            filter.operand.as_str(),
        );
    }
    if let Some(filter) = length {
        query = query.filter_length(&filter.field, comparison(filter.op), filter.operand);
    }

    Ok(query)
}

fn comparison(op: FilterComparison) -> Comparison {
    match op {
        FilterComparison::Eq => Comparison::Eq,
        FilterComparison::Ne => Comparison::Ne,
        FilterComparison::Lt => Comparison::Lt,
        FilterComparison::Le => Comparison::Le,
        FilterComparison::Gt => Comparison::Gt,
        FilterComparison::Ge => Comparison::Ge,
        FilterComparison::StartsWith => Comparison::StartsWith,
        FilterComparison::EndsWith => Comparison::EndsWith,
        FilterComparison::Contains => Comparison::Contains,
    }
}

fn parse_direction(text: &str) -> Option<SortDirection> {
    match text {
        "asc" => Some(SortDirection::Ascending),
        "desc" => Some(SortDirection::Descending),
        _ => None,
    }
}

fn parse_order(order: &[String]) -> Result<Vec<(&str, SortDirection)>, String> {
    order
        .iter()
        .map(|field| {
            let (name, direction) = field.split_once(':').unwrap_or((field, "asc"));
            let direction =
                parse_direction(direction).ok_or("order direction must be asc or desc")?;

            Ok((name, direction))
        })
        .collect()
}

fn apply_order<'a, E: Entity>(
    mut query: Query<'a, E>,
    order: &[(&'a str, SortDirection)],
    descending: bool,
) -> Query<'a, E> {
    if !order.is_empty() {
        query = query.order_by(order);
    }
    if descending {
        query = query.reverse_order();
    }

    query
}

fn summary_measure(name: &str) -> Result<SummaryMeasure, String> {
    match name {
        "count" => Ok(SummaryMeasure::Count),
        "sum" => Ok(SummaryMeasure::Sum),
        "avg" => Ok(SummaryMeasure::Average),
        _ => Err("summary measure must be count, sum or avg".into()),
    }
}

fn group_order(order: crate::transport::FixtureGroupOrder) -> GroupOrder {
    use crate::transport::FixtureGroupOrder as F;
    match order {
        F::Key => GroupOrder::Key,
        F::KeyDesc => GroupOrder::KeyDescending,
        F::First => GroupOrder::FirstOccurrence,
        F::Asc => GroupOrder::AggregateAscending,
        F::Desc => GroupOrder::AggregateDescending,
        F::CountAsc => GroupOrder::Summary(SummaryMeasure::Count, SortDirection::Ascending),
        F::CountDesc => GroupOrder::Summary(SummaryMeasure::Count, SortDirection::Descending),
        F::SumAsc => GroupOrder::Summary(SummaryMeasure::Sum, SortDirection::Ascending),
        F::SumDesc => GroupOrder::Summary(SummaryMeasure::Sum, SortDirection::Descending),
        F::AvgAsc => GroupOrder::Summary(SummaryMeasure::Average, SortDirection::Ascending),
        F::AvgDesc => GroupOrder::Summary(SummaryMeasure::Average, SortDirection::Descending),
    }
}

fn entry_query<'a>(
    db: &'a crate::handles::Database,
    filters: &EntityFilters,
) -> Result<Query<'a, Entry>, String> {
    if filters.entry_id.is_some() {
        return Err("--entry-id applies to Document".into());
    }
    let mut query = db.query::<Entry>();
    if let Some(value) = filters.minimum {
        query = query.filter("amount", Comparison::Ge, value);
    }
    if let Some(value) = filters.category {
        query = query.filter("category", Comparison::Eq, value);
    }

    Ok(query)
}

fn document_query<'a>(
    db: &'a crate::handles::Database,
    filters: &EntityFilters,
) -> Result<Query<'a, Document>, String> {
    if filters.minimum.is_some() || filters.category.is_some() {
        return Err("--min and --category apply to Entry".into());
    }
    let mut query = db.query::<Document>();
    if let Some(value) = filters.entry_id {
        query = query.filter("entry_id", Comparison::Eq, value);
    }

    Ok(query)
}

fn decimal_query<'a>(
    db: &'a crate::handles::Database,
    filters: &EntityFilters,
) -> Result<Query<'a, DecimalRow>, String> {
    if filters.minimum.is_some() || filters.category.is_some() || filters.entry_id.is_some() {
        return Err("--min, --category and --entry-id do not apply to DecimalRow".into());
    }

    Ok(db.query::<DecimalRow>())
}

fn select_groups<'a, E: Entity>(
    mut query: Query<'a, E>,
    select: &FixtureSelect,
    bounds: &'a ic_db_qualification_transport::GroupBounds,
    group_order: Option<GroupOrder>,
) -> Result<Query<'a, E>, String> {
    for (comparison, value) in [
        (Comparison::Ge, bounds.group_min.as_deref()),
        (Comparison::Le, bounds.group_max.as_deref()),
    ] {
        let Some(value) = value else {
            continue;
        };
        let (measure, threshold) = group_threshold(select, value)?;
        query = match measure {
            Some(measure) => query.filter_summary(measure, comparison, threshold),
            None => query.filter_groups(comparison, threshold),
        };
    }
    if let Some(order) = group_order {
        query = query.order_groups(order);
    }

    Ok(query)
}

fn group_threshold<'a>(
    select: &FixtureSelect,
    value: &'a str,
) -> Result<(Option<SummaryMeasure>, ic_db::IndexValue<'a>), String> {
    use ic_db::IndexValue;
    fn parse<T: std::str::FromStr>(value: &str) -> Result<T, String> {
        value.parse().map_err(|_| message(Error::InvalidOperand))
    }
    if value.len() > 64 {
        return Err(message(Error::InvalidOperand));
    }
    let (measure, value) = match select.as_ref() {
        Grouped("category", Summary, Some("amount"))
        | Grouped("zone", Summary, Some("value"))
        | Grouped("zone", Summary, Some("maybe")) => {
            let (name, threshold) = value
                .split_once(':')
                .ok_or("summary bound requires count:VALUE, sum:VALUE or avg:VALUE")?;
            (Some(summary_measure(name)?), threshold)
        }
        _ => (None, value),
    };
    let operand = match (select.as_ref(), measure) {
        (_, Some(SummaryMeasure::Count)) => IndexValue::Nat64(parse(value)?),
        (Grouped("category", Summary, Some("amount")), Some(SummaryMeasure::Sum))
        | (
            Grouped("category", Sum, Some("amount")) | Grouped("entry_id", Sum, Some("priority")),
            None,
        ) => IndexValue::Nat128(parse(value)?),
        (Grouped("entry_id", Sum, Some("score")), None) => IndexValue::Int128(parse(value)?),
        (Grouped("entry_id", Min | Max, Some("note")), None) => value.into(),
        (_, Some(SummaryMeasure::Sum | SummaryMeasure::Average))
        | (
            Grouped("zone", Sum | Avg | Min | Max, Some("value" | "maybe"))
            | Grouped("category", Avg, Some("amount")),
            None,
        ) => IndexValue::Decimal(parse(value)?),
        (_, None) => IndexValue::Nat64(parse(value)?),
    };
    Ok((measure, operand))
}

///
/// ParsedQuery
/// Request options shared by all typed entity dispatch branches.
///
struct ParsedQuery<'a> {
    request: &'a QueryRequest,
    cursor: Option<QueryCursor>,
    order: Vec<(&'a str, SortDirection)>,
}

type EntitySelection<'a, E> =
    fn(Query<'a, E>, &FixtureSelect, Option<usize>) -> Result<Page, String>;

impl ParsedQuery<'_> {
    fn execute<'a, E: Entity>(
        &'a self,
        query: Query<'a, E>,
        columns: &[&str],
        render: fn(E) -> Vec<String>,
        selection: EntitySelection<'a, E>,
    ) -> Result<Page, String> {
        let request = self.request;
        let options = &request.options;
        let query = filter_rows(query, &options.filters)?
            .limit(request.limit as usize)
            .work_limit(request.work as usize)
            .test_output_limit(request.bytes as usize);
        let mut query =
            apply_order(query, &self.order, request.descending).after(self.cursor.as_ref());
        use ic_db_cli::RowMode;
        if matches!(options.rows, RowMode::DistinctPage | RowMode::DistinctTop) {
            query = query.distinct();
        }
        let select = &request.select;
        let query = select_groups(
            query,
            select,
            &options.group_bounds,
            options.group_order.map(group_order),
        )?;

        let top = matches!(options.rows, RowMode::Top | RowMode::DistinctTop)
            .then_some(request.limit as usize);
        if top.is_some() && !select.is_rows() {
            return Err("top requires a row projection".into());
        }

        match select.as_ref() {
            Scalar(Exists, None) => query.exists().map(|r| display_scalar(r, "exists")),
            Scalar(Count, None) => query.count().map(|r| display_scalar(r, "count")),
            Scalar(Count, Some(field)) => {
                query.count_field(field).map(|r| display_scalar(r, "count"))
            }
            Rows("full") => match top {
                Some(n) => query.top(n).map(display_top),
                None => query.fetch(),
            }
            .map(|p| display(p, columns, render)),
            Rows("id") => read_record::<_, IdOnly>(query, top)
                .map(|p| display(p, &["id"], |r| vec![r.id.to_string()])),
            _ => return selection(query, select, top),
        }
        .map_err(message)
    }
}

fn entry_selection(
    query: Query<'_, Entry>,
    select: &FixtureSelect,
    top: Option<usize>,
) -> Result<Page, String> {
    match select.as_ref() {
        Scalar(Avg, Some("amount")) => query
            .avg::<AverageAmount>()
            .map(|r| display_value(r, "amount", |r| r.amount.to_string())),
        Grouped("category", Summary, Some("amount")) => query
            .group_summary::<CategoryOnly, TotalAmount, AverageAmount>()
            .map(|r| display_summary(r, "category", entry_summary_row)),
        Grouped("category", Avg, Some("amount")) => {
            query.group_avg::<CategoryOnly, AverageAmount>().map(|r| {
                display_group_values(
                    r,
                    &["category", "amount"],
                    |k| k.category.to_string(),
                    |v| v.amount.to_string(),
                )
            })
        }
        Grouped("category", Sum, Some("amount")) => {
            query.group_sum::<CategoryOnly, TotalAmount>().map(|r| {
                display_group_values(
                    r,
                    &["category", "amount"],
                    |k| k.category.to_string(),
                    |v| v.amount.to_string(),
                )
            })
        }
        Scalar(Sum, Some("amount")) => query
            .sum::<TotalAmount>()
            .map(|r| display_value(r, "amount", |r| r.amount.to_string())),
        Grouped("category", op @ (Min | Max), Some("amount")) => grouped_extremum(
            query,
            op == Max,
            &["category", "amount"],
            |k: CategoryOnly| k.category.to_string(),
            |r: AmountOnly| r.amount.to_string(),
        ),
        Scalar(op @ (Min | Max), Some("amount")) => {
            extremum(query, op == Max, "amount", |r: AmountOnly| {
                r.amount.to_string()
            })
        }
        Scalar(DistinctCount, Some("category")) => query
            .count_distinct::<CategoryOnly>()
            .map(|r| display_scalar(r, "count")),
        Scalar(DistinctCount, Some("amount")) => query
            .count_distinct::<AmountOnly>()
            .map(|r| display_scalar(r, "count")),
        Grouped("category", DistinctCount, Some("amount")) => query
            .group_count_distinct::<CategoryOnly, AmountOnly>()
            .map(|r| display_groups(r, "category", |k| k.category.to_string())),
        Grouped("category", DistinctCount, Some("category")) => query
            .group_count_distinct::<CategoryOnly, CategoryOnly>()
            .map(|r| display_groups(r, "category", |k| k.category.to_string())),
        Grouped("category", Count, None) => query
            .group_count::<CategoryOnly>()
            .map(|r| display_groups(r, "category", |k| k.category.to_string())),
        Grouped("category", Count, Some(field)) => query
            .group_count_field::<CategoryOnly>(field)
            .map(|r| display_groups(r, "category", |k| k.category.to_string())),
        Rows("id,amount") => read_record::<_, EntrySummary>(query, top).map(|p| {
            display(p, &["id", "amount"], |r| {
                vec![r.id.to_string(), r.amount.to_string()]
            })
        }),
        Rows("category") => read_record::<_, CategoryOnly>(query, top)
            .map(|p| display(p, &["category"], |r| vec![r.category.to_string()])),
        _ => return Err("unsupported projection or aggregate".into()),
    }
    .map_err(message)
}

fn document_selection(
    query: Query<'_, Document>,
    select: &FixtureSelect,
    top: Option<usize>,
) -> Result<Page, String> {
    match select.as_ref() {
        Grouped("entry_id", Sum, Some("priority")) => {
            query.group_sum::<EntryIdOnly, TotalPriority>().map(|r| {
                display_group_values(
                    r,
                    &["entry_id", "priority"],
                    |k| k.entry_id.to_string(),
                    |v| optional(v.priority),
                )
            })
        }
        Grouped("entry_id", Sum, Some("score")) => {
            query.group_sum::<EntryIdOnly, TotalScore>().map(|r| {
                display_group_values(
                    r,
                    &["entry_id", "score"],
                    |k| k.entry_id.to_string(),
                    |v| v.score.to_string(),
                )
            })
        }
        Scalar(Sum, Some("priority")) => query
            .sum::<TotalPriority>()
            .map(|r| display_value(r, "priority", |r| optional(r.priority))),
        Scalar(Sum, Some("score")) => query
            .sum::<TotalScore>()
            .map(|r| display_value(r, "score", |r| r.score.to_string())),
        Grouped("entry_id", op @ (Min | Max), Some("note")) => grouped_extremum(
            query,
            op == Max,
            &["entry_id", "note"],
            |k: EntryIdOnly| k.entry_id.to_string(),
            |r: NoteOnly| optional(r.note),
        ),
        Grouped("entry_id", op @ (Min | Max), Some("priority")) => grouped_extremum(
            query,
            op == Max,
            &["entry_id", "priority"],
            |k: EntryIdOnly| k.entry_id.to_string(),
            |r: PriorityOnly| optional(r.priority),
        ),
        Scalar(op @ (Min | Max), Some("note")) => {
            extremum(query, op == Max, "note", |r: NoteOnly| optional(r.note))
        }
        Scalar(op @ (Min | Max), Some("priority")) => {
            extremum(query, op == Max, "priority", |r: PriorityOnly| {
                optional(r.priority)
            })
        }
        Scalar(DistinctCount, Some("note")) => query
            .count_distinct::<NoteOnly>()
            .map(|r| display_scalar(r, "count")),
        Grouped("entry_id", DistinctCount, Some("note")) => query
            .group_count_distinct::<EntryIdOnly, NoteOnly>()
            .map(|r| display_groups(r, "entry_id", |k| k.entry_id.to_string())),
        Rows("title") => read_record::<_, TitleOnly>(query, top)
            .map(|p| display(p, &["title"], |r| vec![r.title])),
        Rows("note") => read_record::<_, NoteOnly>(query, top)
            .map(|p| display(p, &["note"], |r| vec![r.note.unwrap_or_else(|| "—".into())])),
        _ => return Err("unsupported projection or aggregate".into()),
    }
    .map_err(message)
}

fn decimal_selection(
    query: Query<'_, DecimalRow>,
    select: &FixtureSelect,
    top: Option<usize>,
) -> Result<Page, String> {
    match select.as_ref() {
        Grouped("zone", Summary, Some("value")) => query
            .group_summary::<ZoneOnly, TotalDecimal, TotalDecimal>()
            .map(|r| display_summary(r, "zone", decimal_summary_row)),
        Grouped("zone", Summary, Some("maybe")) => query
            .group_summary::<ZoneOnly, OptionalDecimal, OptionalDecimal>()
            .map(|r| display_summary(r, "zone", optional_summary_row)),
        Grouped("zone", Count, None) => query
            .group_count::<ZoneOnly>()
            .map(|r| display_groups(r, "zone", |k| k.zone.to_string())),
        Scalar(DistinctCount, Some("value")) => query
            .count_distinct::<TotalDecimal>()
            .map(|r| display_scalar(r, "count")),
        Grouped("zone", DistinctCount, Some("value")) => query
            .group_count_distinct::<ZoneOnly, TotalDecimal>()
            .map(|r| display_groups(r, "zone", |k| k.zone.to_string())),
        Grouped("zone", Count, Some("value")) => query
            .group_count_field::<ZoneOnly>("value")
            .map(|r| display_groups(r, "zone", |k| k.zone.to_string())),
        Scalar(DistinctCount, Some("maybe")) => query
            .count_distinct::<OptionalDecimal>()
            .map(|r| display_scalar(r, "count")),
        Grouped("zone", DistinctCount, Some("maybe")) => query
            .group_count_distinct::<ZoneOnly, OptionalDecimal>()
            .map(|r| display_groups(r, "zone", |k| k.zone.to_string())),
        Grouped("zone", Count, Some("maybe")) => query
            .group_count_field::<ZoneOnly>("maybe")
            .map(|r| display_groups(r, "zone", |k| k.zone.to_string())),
        Rows("value") => read_record::<_, TotalDecimal>(query, top)
            .map(|p| display(p, &["value"], |r| vec![r.value.to_string()])),
        Rows("maybe") => read_record::<_, OptionalDecimal>(query, top)
            .map(|p| display(p, &["maybe"], |r| vec![optional(r.maybe)])),
        Scalar(op, Some(field)) | Grouped("zone", op, Some(field)) => {
            let grouped = matches!(select, FixtureSelect::Grouped(..));
            match field {
                "value" => decimal_measure(query, op, grouped, field, |r: TotalDecimal| {
                    r.value.to_string()
                }),
                "maybe" => decimal_measure(query, op, grouped, field, |r: OptionalDecimal| {
                    optional(r.maybe)
                }),
                _ => return Err("unsupported projection or aggregate".into()),
            }
        }
        _ => return Err("unsupported projection or aggregate".into()),
    }
    .map_err(message)
}

fn decimal_measure<E: Entity, R: Value>(
    query: Query<'_, E>,
    op: ic_db_cli::selector::Operation,
    grouped: bool,
    column: &str,
    render: fn(R) -> String,
) -> Result<Page, Error> {
    if grouped {
        let result = match op {
            Sum => query.group_sum::<ZoneOnly, R>(),
            Avg => query.group_avg::<ZoneOnly, R>(),
            Min => query.group_min::<ZoneOnly, R>(),
            Max => query.group_max::<ZoneOnly, R>(),
            _ => return Err(Error::InvalidQuery),
        }?;
        Ok(display_group_values(
            result,
            &["zone", column],
            |k| k.zone.to_string(),
            render,
        ))
    } else {
        let result = match op {
            Sum => query.sum::<R>(),
            Avg => query.avg::<R>(),
            Min => query.min::<R>(),
            Max => query.max::<R>(),
            _ => return Err(Error::InvalidQuery),
        }?;
        Ok(display_value(result, column, render))
    }
}
fn grouped_extremum<E: Entity, K: Value, R: Value>(
    query: Query<'_, E>,
    maximum: bool,
    columns: &[&str; 2],
    key: fn(K) -> String,
    render: fn(R) -> String,
) -> Result<Page, Error> {
    let r = if maximum {
        query.group_max::<K, R>()?
    } else {
        query.group_min::<K, R>()?
    };

    Ok(display_group_values(r, columns, key, render))
}

fn summary_cells(
    key: String,
    count: u64,
    sum: Option<impl ToString>,
    average: Option<impl ToString>,
) -> Vec<String> {
    vec![key, count.to_string(), optional(sum), optional(average)]
}

fn entry_summary_row(
    g: ic_db::GroupSummary<CategoryOnly, TotalAmount, AverageAmount>,
) -> Vec<String> {
    summary_cells(
        g.key.category.to_string(),
        g.count,
        g.sum.map(|r| r.amount),
        g.average.map(|r| r.amount),
    )
}

fn decimal_summary_row(
    g: ic_db::GroupSummary<ZoneOnly, TotalDecimal, TotalDecimal>,
) -> Vec<String> {
    summary_cells(
        g.key.zone.to_string(),
        g.count,
        g.sum.map(|r| r.value),
        g.average.map(|r| r.value),
    )
}

fn optional_summary_row(
    g: ic_db::GroupSummary<ZoneOnly, OptionalDecimal, OptionalDecimal>,
) -> Vec<String> {
    summary_cells(
        g.key.zone.to_string(),
        g.count,
        g.sum.and_then(|r| r.maybe),
        g.average.and_then(|r| r.maybe),
    )
}

fn summary_table<T>(
    groups: Vec<T>,
    key: &str,
    render: fn(T) -> Vec<String>,
) -> (Vec<String>, Vec<Vec<String>>) {
    (
        [key, "count", "sum", "avg"].map(String::from).into(),
        groups.into_iter().map(render).collect(),
    )
}

fn display_summary<T>(r: Aggregate<Vec<T>>, key: &str, render: fn(T) -> Vec<String>) -> Page {
    aggregate_page(r, |groups| summary_table(groups, key, render))
}

fn aggregate_page<T>(
    r: Aggregate<T>,
    table: impl FnOnce(T) -> (Vec<String>, Vec<Vec<String>>),
) -> Page {
    let (columns, rows) = table(r.value);

    Page {
        page: DisplayPage {
            columns,
            rows,
            next: None,
        },
        examined: r.examined as u32,
        fetched: r.fetched as u32,
        output_bytes: r.output_bytes as u32,
    }
}

fn display_group_values<K, R>(
    r: Aggregate<Vec<GroupValue<K, R>>>,
    columns: &[&str; 2],
    key: fn(K) -> String,
    render: fn(R) -> String,
) -> Page {
    aggregate_page(r, |rows| value_table(rows, columns, key, render))
}

fn value_table<K, R>(
    rows: Vec<GroupValue<K, R>>,
    columns: &[&str; 2],
    key: fn(K) -> String,
    render: fn(R) -> String,
) -> (Vec<String>, Vec<Vec<String>>) {
    (
        columns.iter().map(|c| (*c).into()).collect(),
        rows.into_iter()
            .map(|g| vec![key(g.key), g.value.map_or_else(|| "—".into(), render)])
            .collect(),
    )
}

fn extremum<E: Entity, R: Value>(
    query: Query<'_, E>,
    maximum: bool,
    column: &str,
    render: fn(R) -> String,
) -> Result<Page, Error> {
    let r = if maximum {
        query.max::<R>()?
    } else {
        query.min::<R>()?
    };

    Ok(display_value(r, column, render))
}

fn display_value<R>(r: Aggregate<Option<R>>, column: &str, render: fn(R) -> String) -> Page {
    aggregate_page(r, |value| {
        (
            vec![column.into()],
            value.into_iter().map(|value| vec![render(value)]).collect(),
        )
    })
}

fn display_scalar<T: ToString>(r: Aggregate<T>, column: &str) -> Page {
    aggregate_page(r, |value| {
        (vec![column.into()], vec![vec![value.to_string()]])
    })
}

fn display_groups<K>(r: Aggregate<Vec<GroupCount<K>>>, column: &str, key: fn(K) -> String) -> Page {
    aggregate_page(r, |rows| count_table(rows, column, key))
}

fn count_table<K>(
    rows: Vec<GroupCount<K>>,
    column: &str,
    key: fn(K) -> String,
) -> (Vec<String>, Vec<Vec<String>>) {
    (
        vec![column.into(), "count".into()],
        rows.into_iter()
            .map(|g| vec![key(g.key), g.count.to_string()])
            .collect(),
    )
}

fn read_record<E: Entity, R: ic_db::Value>(
    query: Query<'_, E>,
    top: Option<usize>,
) -> Result<QueryPage<R>, Error> {
    let record = query.select_as::<R>();
    match top {
        Some(n) => record.top(n).map(display_top),
        None => record.fetch(),
    }
}

// The fixture uses one display DTO for ranked results and cursor pages.
fn display_top<T>(result: ic_db::TopRows<T>) -> QueryPage<T> {
    QueryPage {
        rows: result.rows,
        next: None,
        examined: result.examined,
        fetched: result.fetched,
        output_bytes: result.output_bytes,
    }
}

pub(super) fn display<T>(
    page: QueryPage<T>,
    columns: &[&str],
    render: fn(T) -> Vec<String>,
) -> Page {
    Page {
        page: DisplayPage {
            columns: columns.iter().map(|c| (*c).to_owned()).collect(),
            rows: page.rows.into_iter().map(render).collect(),
            next: page.next.map(|c| c.to_bytes()),
        },
        examined: page.examined as u32,
        fetched: page.fetched as u32,
        output_bytes: page.output_bytes as u32,
    }
}

fn optional(value: Option<impl ToString>) -> String {
    value.map_or_else(|| "—".into(), |v| v.to_string())
}

pub(super) fn message(error: Error) -> String {
    match error {
        Error::InvalidCursor => {
            "invalid cursor or different entity, filters, order, projection or DISTINCT setting"
                .into()
        }
        Error::InvalidQuery => {
            "unsupported order, projection, DISTINCT or aggregate shape for this entity".into()
        }
        Error::TooManyRows => "sorted matches exceed the page size. Use an indexed order to page or --top N for a ranked result".into(),
        Error::RowTooLarge => "one matching result exceeds the output budget".into(),
        Error::ArithmeticOverflow => "aggregate exceeds its declared result range".into(),
        Error::Limit => "query exceeds a database limit".into(),
        other => format!("database refused query: {other:?}"),
    }
}
