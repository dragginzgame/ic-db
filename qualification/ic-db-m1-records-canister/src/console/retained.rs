//! Thin local CLI adapter: product jobs own accumulation, progress and pages.

use super::{
    AmountOnly, AverageAmount, CategoryOnly, EntryIdOnly, NoteOnly, OptionalDecimal, PriorityOnly,
    TotalAmount, TotalDecimal, TotalPriority, TotalScore, ZoneOnly,
    blob::{self, Optional, Payload},
    decimal_query, document_query, entry_query, optional, select_groups,
};
use crate::{
    aggregate_store::open_jobs,
    handles::{AggregateJobs, Query},
    open, runtime,
    schema::{BinaryObject, DecimalRow, Document, Entry},
};
use ic_db::{
    Entity, Error, GroupCount, GroupCursor, GroupPage, GroupValue, JobHandle, JobOutcome, JobStep,
    Timestamp,
};
use ic_db_cli::selector::{
    FixtureSelect::{self, Grouped, Scalar},
    Operation::*,
};
use ic_db_qualification_transport::{
    DisplayPage, RetainedPhase, RetainedProgress as Response, RetainedResume,
    RetainedSelection as Selection,
};

// aggregate_start
// Start a retained console aggregate and return its handle.
// guard  : validates the request frame for method 120.
// limits : 64 KiB request, 64 KiB reply.
#[ic_platform_runtime::update(
    runtime = ic_platform_runtime,
    name = "aggregate_start",
    guard = crate::transport::admit::<120>,
    decode = crate::transport::decode_timed::<_, 120>,
    encode = crate::transport::encode::<_, 120>,
    max_bytes = 65_536,
    on_error = crate::transport::endpoint_error
)]
fn aggregate_start((selection, time_ns): (Selection, u64)) -> Result<Vec<u8>, String> {
    start_at(&selection, crate::message_time(time_ns))
}

// aggregate_resume
// Advance the retained selection or read a completed result page.
// guard  : validates the request frame for method 121.
// limits : 64 KiB request, 64 KiB reply.
#[ic_platform_runtime::update(
    runtime = ic_platform_runtime,
    name = "aggregate_resume",
    guard = crate::transport::admit::<121>,
    decode = crate::transport::decode_timed::<_, 121>,
    encode = crate::transport::encode::<_, 121>,
    max_bytes = 65_536,
    on_error = crate::transport::endpoint_error
)]
fn aggregate_resume((request, time_ns): (RetainedResume, u64)) -> Result<Response, String> {
    resume_at(&request, crate::message_time(time_ns))
}

// aggregate_cancel
// Cancel the retained aggregate identified by the supplied handle.
// guard  : validates the request frame for method 122.
// limits : 64 KiB request, 64 KiB reply.
#[ic_platform_runtime::update(
    runtime = ic_platform_runtime,
    name = "aggregate_cancel",
    guard = crate::transport::admit::<122>,
    decode = crate::transport::decode::<_, 122>,
    encode = crate::transport::encode::<_, 122>,
    max_bytes = 65_536,
    on_error = crate::transport::endpoint_error
)]
#[expect(
    clippy::needless_pass_by_value,
    reason = "Platform entrypoints receive an owned decoded request"
)]
fn aggregate_cancel(handle: Vec<u8>) -> Result<(), String> {
    let host = runtime();
    let handle = JobHandle::from_bytes(&handle).map_err(|e| e.to_string())?;

    open_jobs(&host).cancel(&handle).map_err(|e| e.to_string())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Paging {
    Scalar,
    Distinct,
    Grouped,
}

// Each selector names the product operation used for both calls. Only a
// completed resume renders rows for the console.
macro_rules! selectors {
    ($name:ident for $entity:ident ($query:ident) {
        $($shape:ident { $($variant:ident => $text:pat => $operation:expr => $render:expr;)+ })+
    }) => {
        #[derive(Clone, Copy)]
        enum $name { $($($variant,)+)+ }

        impl $name {
            fn parse(text: &FixtureSelect) -> Result<Self, Error> {
                match text.as_ref() {
                    $($($text => Ok(Self::$variant),)+)+
                    _ => Err(Error::InvalidQuery),
                }
            }

            fn paging(self) -> Paging {
                match self { $( $(Self::$variant)|+ => Paging::$shape, )+ }
            }

            fn start(
                self,
                query: Query<'_, $entity>,
                jobs: &mut AggregateJobs,
                now: Timestamp,
                expires: Timestamp,
            ) -> Result<JobHandle, Error> {
                let $query = query.retained();
                match self { $($(Self::$variant => $operation.start(jobs, now, expires),)+)+ }
            }

            fn resume<'a>(
                self,
                $query: RetainedQuery<'a, $entity>,
                jobs: &mut AggregateJobs,
                resume: &Resume<'a>,
            ) -> Result<Response, Error> {
                match self {
                    $($(Self::$variant => selectors!(@resume $shape, $operation, jobs, resume).map($render),)+)+
                }
            }
        }
    };
    (@resume Scalar, $op:expr, $jobs:ident, $resume:ident) => {
        $op.resume($jobs, $resume.handle, $resume.request.sequence, $resume.now)
    };
    (@resume $paged:ident, $op:expr, $jobs:ident, $resume:ident) => {
        $resume.page($op, $jobs)
    };
}

selectors! { EntrySelector for Entry(query) {
    Scalar {
        Count => Scalar(Count, None)
            => query.count() => display_count;
        CountAmount => Scalar(Count, Some("amount"))
            => query.count_field("amount") => display_count;
        DistinctCountAmount => Scalar(DistinctCount, Some("amount"))
            => query.count_distinct::<AmountOnly>() => display_count;
        DistinctCountCategory => Scalar(DistinctCount, Some("category"))
            => query.count_distinct::<CategoryOnly>() => display_count;
        SumAmount => Scalar(Sum, Some("amount"))
            => query.sum::<TotalAmount>()
            => |step| display_optional(step, "amount", |r| r.amount.to_string());
        AvgAmount => Scalar(Avg, Some("amount"))
            => query.avg::<AverageAmount>()
            => |step| display_optional(step, "amount", |r| r.amount.to_string());
        MinAmount => Scalar(Min, Some("amount"))
            => query.min::<AmountOnly>()
            => |step| display_optional(step, "amount", |r| r.amount.to_string());
        MaxAmount => Scalar(Max, Some("amount"))
            => query.max::<AmountOnly>()
            => |step| display_optional(step, "amount", |r| r.amount.to_string());
    }
    Distinct {
        DistinctAmount => Scalar(Distinct, Some("amount"))
            => query.distinct::<AmountOnly>() => display_amounts;
    }
    Grouped {
        CategoryCount => Grouped("category", Count, None)
            => query.group_count::<CategoryOnly>()
            => |step| display_counts(step, "category", |k| k.category.to_string());
        CategoryCountAmount => Grouped("category", Count, Some("amount"))
            => query.group_count_field::<CategoryOnly>("amount")
            => |step| display_counts(step, "category", |k| k.category.to_string());
        CategoryDistinctCountAmount => Grouped("category", DistinctCount, Some("amount"))
            => query.group_count_distinct::<CategoryOnly, AmountOnly>()
            => |step| display_counts(step, "category", |k| k.category.to_string());
        CategoryDistinctCountCategory => Grouped("category", DistinctCount, Some("category"))
            => query.group_count_distinct::<CategoryOnly, CategoryOnly>()
            => |step| display_counts(step, "category", |k| k.category.to_string());
        CategorySummaryAmount => Grouped("category", Summary, Some("amount"))
            => query.group_summary::<CategoryOnly, TotalAmount, AverageAmount>()
            => |step| display_summary(step, "category", super::entry_summary_row);
        CategorySumAmount => Grouped("category", Sum, Some("amount"))
            => query.group_sum::<CategoryOnly, TotalAmount>()
            => |step| display_values(step, ["category", "amount"], |k| k.category.to_string(), |r| r.amount.to_string());
        CategoryAvgAmount => Grouped("category", Avg, Some("amount"))
            => query.group_avg::<CategoryOnly, AverageAmount>()
            => |step| display_values(step, ["category", "amount"], |k| k.category.to_string(), |r| r.amount.to_string());
        CategoryMinAmount => Grouped("category", Min, Some("amount"))
            => query.group_min::<CategoryOnly, AmountOnly>()
            => |step| display_values(step, ["category", "amount"], |k| k.category.to_string(), |r| r.amount.to_string());
        CategoryMaxAmount => Grouped("category", Max, Some("amount"))
            => query.group_max::<CategoryOnly, AmountOnly>()
            => |step| display_values(step, ["category", "amount"], |k| k.category.to_string(), |r| r.amount.to_string());
    }
}}

selectors! { DecimalRowSelector for DecimalRow(query) {
    Scalar {
        CountValue => Scalar(Count, Some("value"))
            => query.count_field("value") => display_count;
        DistinctCountValue => Scalar(DistinctCount, Some("value"))
            => query.count_distinct::<TotalDecimal>() => display_count;
        CountMaybe => Scalar(Count, Some("maybe"))
            => query.count_field("maybe") => display_count;
        DistinctCountMaybe => Scalar(DistinctCount, Some("maybe"))
            => query.count_distinct::<OptionalDecimal>() => display_count;
        Count => Scalar(Count, None)
            => query.count() => display_count;
        MinValue => Scalar(Min, Some("value"))
            => query.min::<TotalDecimal>()
            => |step| display_optional(step, "value", |r| r.value.to_string());
        MaxValue => Scalar(Max, Some("value"))
            => query.max::<TotalDecimal>()
            => |step| display_optional(step, "value", |r| r.value.to_string());
        MinMaybe => Scalar(Min, Some("maybe"))
            => query.min::<OptionalDecimal>()
            => |step| display_optional(step, "maybe", |r| optional(r.maybe));
        MaxMaybe => Scalar(Max, Some("maybe"))
            => query.max::<OptionalDecimal>()
            => |step| display_optional(step, "maybe", |r| optional(r.maybe));
        SumValue => Scalar(Sum, Some("value"))
            => query.sum::<TotalDecimal>()
            => |step| display_optional(step, "value", |r| r.value.to_string());
        AvgValue => Scalar(Avg, Some("value"))
            => query.avg::<TotalDecimal>()
            => |step| display_optional(step, "value", |r| r.value.to_string());
        SumMaybe => Scalar(Sum, Some("maybe"))
            => query.sum::<OptionalDecimal>()
            => |step| display_optional(step, "maybe", |r| optional(r.maybe));
        AvgMaybe => Scalar(Avg, Some("maybe"))
            => query.avg::<OptionalDecimal>()
            => |step| display_optional(step, "maybe", |r| optional(r.maybe));
    }
    Grouped {
        ZoneCountValue => Grouped("zone", Count, Some("value"))
            => query.group_count_field::<ZoneOnly>("value")
            => |step| display_counts(step, "zone", |k| k.zone.to_string());
        ZoneDistinctCountValue => Grouped("zone", DistinctCount, Some("value"))
            => query.group_count_distinct::<ZoneOnly, TotalDecimal>()
            => |step| display_counts(step, "zone", |k| k.zone.to_string());
        ZoneCountMaybe => Grouped("zone", Count, Some("maybe"))
            => query.group_count_field::<ZoneOnly>("maybe")
            => |step| display_counts(step, "zone", |k| k.zone.to_string());
        ZoneDistinctCountMaybe => Grouped("zone", DistinctCount, Some("maybe"))
            => query.group_count_distinct::<ZoneOnly, OptionalDecimal>()
            => |step| display_counts(step, "zone", |k| k.zone.to_string());
        ZoneCount => Grouped("zone", Count, None)
            => query.group_count::<ZoneOnly>()
            => |step| display_counts(step, "zone", |k| k.zone.to_string());
        ZoneMinValue => Grouped("zone", Min, Some("value"))
            => query.group_min::<ZoneOnly, TotalDecimal>()
            => |step| display_values(step, ["zone", "value"], |k| k.zone.to_string(), |r| r.value.to_string());
        ZoneMaxValue => Grouped("zone", Max, Some("value"))
            => query.group_max::<ZoneOnly, TotalDecimal>()
            => |step| display_values(step, ["zone", "value"], |k| k.zone.to_string(), |r| r.value.to_string());
        ZoneMinMaybe => Grouped("zone", Min, Some("maybe"))
            => query.group_min::<ZoneOnly, OptionalDecimal>()
            => |step| display_values(step, ["zone", "maybe"], |k| k.zone.to_string(), |r| optional(r.maybe));
        ZoneMaxMaybe => Grouped("zone", Max, Some("maybe"))
            => query.group_max::<ZoneOnly, OptionalDecimal>()
            => |step| display_values(step, ["zone", "maybe"], |k| k.zone.to_string(), |r| optional(r.maybe));
        ZoneSummaryValue => Grouped("zone", Summary, Some("value"))
            => query.group_summary::<ZoneOnly, TotalDecimal, TotalDecimal>()
            => |step| display_summary(step, "zone", super::decimal_summary_row);
        ZoneSummaryMaybe => Grouped("zone", Summary, Some("maybe"))
            => query.group_summary::<ZoneOnly, OptionalDecimal, OptionalDecimal>()
            => |step| display_summary(step, "zone", super::optional_summary_row);
        ZoneSumValue => Grouped("zone", Sum, Some("value"))
            => query.group_sum::<ZoneOnly, TotalDecimal>()
            => |step| display_values(step, ["zone", "value"], |k| k.zone.to_string(), |r| r.value.to_string());
        ZoneAvgValue => Grouped("zone", Avg, Some("value"))
            => query.group_avg::<ZoneOnly, TotalDecimal>()
            => |step| display_values(step, ["zone", "value"], |k| k.zone.to_string(), |r| r.value.to_string());
        ZoneSumMaybe => Grouped("zone", Sum, Some("maybe"))
            => query.group_sum::<ZoneOnly, OptionalDecimal>()
            => |step| display_values(step, ["zone", "maybe"], |k| k.zone.to_string(), |r| optional(r.maybe));
        ZoneAvgMaybe => Grouped("zone", Avg, Some("maybe"))
            => query.group_avg::<ZoneOnly, OptionalDecimal>()
            => |step| display_values(step, ["zone", "maybe"], |k| k.zone.to_string(), |r| optional(r.maybe));
    }
}}

selectors! { DocumentSelector for Document(query) {
    Scalar {
        Count => Scalar(Count, None)
            => query.count() => display_count;
        CountNote => Scalar(Count, Some("note"))
            => query.count_field("note") => display_count;
        CountPriority => Scalar(Count, Some("priority"))
            => query.count_field("priority") => display_count;
        DistinctCountNote => Scalar(DistinctCount, Some("note"))
            => query.count_distinct::<NoteOnly>() => display_count;
        MinNote => Scalar(Min, Some("note"))
            => query.min::<NoteOnly>()
            => |step| display_optional(step, "note", |r| optional(r.note));
        MaxNote => Scalar(Max, Some("note"))
            => query.max::<NoteOnly>()
            => |step| display_optional(step, "note", |r| optional(r.note));
        MinPriority => Scalar(Min, Some("priority"))
            => query.min::<PriorityOnly>()
            => |step| display_optional(step, "priority", |r| optional(r.priority));
        MaxPriority => Scalar(Max, Some("priority"))
            => query.max::<PriorityOnly>()
            => |step| display_optional(step, "priority", |r| optional(r.priority));
        SumPriority => Scalar(Sum, Some("priority"))
            => query.sum::<TotalPriority>()
            => |step| display_optional(step, "priority", |r| optional(r.priority));
        SumScore => Scalar(Sum, Some("score"))
            => query.sum::<TotalScore>()
            => |step| display_optional(step, "score", |r| r.score.to_string());
    }
    Grouped {
        EntryIdCount => Grouped("entry_id", Count, None)
            => query.group_count::<EntryIdOnly>()
            => |step| display_counts(step, "entry_id", |k| k.entry_id.to_string());
        EntryIdCountNote => Grouped("entry_id", Count, Some("note"))
            => query.group_count_field::<EntryIdOnly>("note")
            => |step| display_counts(step, "entry_id", |k| k.entry_id.to_string());
        EntryIdCountPriority => Grouped("entry_id", Count, Some("priority"))
            => query.group_count_field::<EntryIdOnly>("priority")
            => |step| display_counts(step, "entry_id", |k| k.entry_id.to_string());
        EntryIdDistinctCountNote => Grouped("entry_id", DistinctCount, Some("note"))
            => query.group_count_distinct::<EntryIdOnly, NoteOnly>()
            => |step| display_counts(step, "entry_id", |k| k.entry_id.to_string());
        EntryIdMinNote => Grouped("entry_id", Min, Some("note"))
            => query.group_min::<EntryIdOnly, NoteOnly>()
            => |step| display_values(step, ["entry_id", "note"], |k| k.entry_id.to_string(), |r| optional(r.note));
        EntryIdMaxNote => Grouped("entry_id", Max, Some("note"))
            => query.group_max::<EntryIdOnly, NoteOnly>()
            => |step| display_values(step, ["entry_id", "note"], |k| k.entry_id.to_string(), |r| optional(r.note));
        EntryIdMinPriority => Grouped("entry_id", Min, Some("priority"))
            => query.group_min::<EntryIdOnly, PriorityOnly>()
            => |step| display_values(step, ["entry_id", "priority"], |k| k.entry_id.to_string(), |r| optional(r.priority));
        EntryIdMaxPriority => Grouped("entry_id", Max, Some("priority"))
            => query.group_max::<EntryIdOnly, PriorityOnly>()
            => |step| display_values(step, ["entry_id", "priority"], |k| k.entry_id.to_string(), |r| optional(r.priority));
        EntryIdSumPriority => Grouped("entry_id", Sum, Some("priority"))
            => query.group_sum::<EntryIdOnly, TotalPriority>()
            => |step| display_values(step, ["entry_id", "priority"], |k| k.entry_id.to_string(), |r| optional(r.priority));
        EntryIdSumScore => Grouped("entry_id", Sum, Some("score"))
            => query.group_sum::<EntryIdOnly, TotalScore>()
            => |step| display_values(step, ["entry_id", "score"], |k| k.entry_id.to_string(), |r| r.score.to_string());
    }
}}

selectors! { BinaryObjectSelector for BinaryObject(query) {
    Scalar {
        Count => Scalar(Count, None)
            => query.count() => display_count;
        CountPayload => Scalar(Count, Some("payload"))
            => query.count_field("payload") => display_count;
        CountOptional => Scalar(Count, Some("optional"))
            => query.count_field("optional") => display_count;
        DistinctCountPayload => Scalar(DistinctCount, Some("payload"))
            => query.count_distinct::<Payload>() => display_count;
        DistinctCountOptional => Scalar(DistinctCount, Some("optional"))
            => query.count_distinct::<Optional>() => display_count;
        MinPayload => Scalar(Min, Some("payload"))
            => query.min::<Payload>()
            => |step| display_optional(step, "payload", |r| super::hex(&r.payload));
        MaxPayload => Scalar(Max, Some("payload"))
            => query.max::<Payload>()
            => |step| display_optional(step, "payload", |r| super::hex(&r.payload));
        MinOptional => Scalar(Min, Some("optional"))
            => query.min::<Optional>() => display_blob_extremum;
        MaxOptional => Scalar(Max, Some("optional"))
            => query.max::<Optional>() => display_blob_extremum;
    }
    Grouped {
        PayloadCount => Grouped("payload", Count, None)
            => query.group_count::<Payload>()
            => |step| display_counts(step, "payload", |k| super::hex(&k.payload));
        PayloadCountOptional => Grouped("payload", Count, Some("optional"))
            => query.group_count_field::<Payload>("optional")
            => |step| display_counts(step, "payload", |k| super::hex(&k.payload));
        OptionalCount => Grouped("optional", Count, None)
            => query.group_count::<Optional>()
            => |step| display_counts(step, "optional", |k| blob::optional_hex(k.optional));
        OptionalCountOptional => Grouped("optional", Count, Some("optional"))
            => query.group_count_field::<Optional>("optional")
            => |step| display_counts(step, "optional", |k| blob::optional_hex(k.optional));
    }
}}

enum ConfiguredQuery<'a> {
    Entry(EntrySelector, Query<'a, Entry>),
    Document(DocumentSelector, Query<'a, Document>),
    DecimalRow(DecimalRowSelector, Query<'a, DecimalRow>),
    BinaryObject(BinaryObjectSelector, Query<'a, BinaryObject>),
}

impl<'a> ConfiguredQuery<'a> {
    fn build(db: &'a crate::handles::Database, selection: &'a Selection) -> Result<Self, String> {
        macro_rules! configured_entity {
            ($entity:ident, $selector:ident, $query:path) => {{
                let selector = $selector::parse(&selection.select).map_err(|e| e.to_string())?;
                let query = $query(db, &selection.entity_filters)?;
                Self::$entity(selector, configured(query, selection, selector.paging())?)
            }};
        }
        Ok(match selection.entity.as_str() {
            "Entry" => configured_entity!(Entry, EntrySelector, entry_query),
            "Document" => configured_entity!(Document, DocumentSelector, document_query),
            "DecimalRow" => configured_entity!(DecimalRow, DecimalRowSelector, decimal_query),
            "BinaryObject" => configured_entity!(BinaryObject, BinaryObjectSelector, blob::query),
            _ => return Err(Error::InvalidQuery.to_string()),
        })
    }
}

// Reconstructed on every call; product admission binds these semantics to the job.
fn configured<'a, E: Entity>(
    query: Query<'a, E>,
    selection: &'a Selection,
    paging: Paging,
) -> Result<Query<'a, E>, String> {
    let Selection {
        select,
        limit,
        group_bounds,
        group_order,
        filters,
        order: (order, descending),
        ..
    } = selection;
    if paging == Paging::Distinct && *limit != 32 {
        return Err("use --page-size for retained DISTINCT".into());
    }
    let query = super::filter_rows(query, filters)?;
    let query = super::apply_order(query, &super::parse_order(order)?, *descending);

    select_groups(
        query.limit(*limit as usize),
        select,
        group_bounds,
        group_order.map(super::group_order),
    )
}

pub(super) fn start_at(selection: &Selection, now: Timestamp) -> Result<Vec<u8>, String> {
    let host = runtime();
    let db = open(&host);
    let mut jobs = open_jobs(&host);
    let expires = Timestamp::from_millis(
        now.as_millis()
            .checked_add(60_000)
            .ok_or("clock overflow")?,
    );
    let result = match ConfiguredQuery::build(&db, selection)? {
        ConfiguredQuery::Entry(selector, query) => selector.start(query, &mut jobs, now, expires),
        ConfiguredQuery::Document(selector, query) => {
            selector.start(query, &mut jobs, now, expires)
        }
        ConfiguredQuery::DecimalRow(selector, query) => {
            selector.start(query, &mut jobs, now, expires)
        }
        ConfiguredQuery::BinaryObject(selector, query) => {
            selector.start(query, &mut jobs, now, expires)
        }
    };

    result
        .map(|handle| handle.to_bytes())
        .map_err(|e| e.to_string())
}

fn display<T>(step: JobStep<T>, convert: impl FnOnce(T) -> DisplayPage) -> Response {
    Response {
        sequence: step.sequence,
        examined: step.examined,
        input_bytes: step.input_bytes,
        output_bytes: step.output_bytes as u64,
        phase: match step.outcome {
            JobOutcome::Running => RetainedPhase::Running,
            JobOutcome::Complete(value) => RetainedPhase::Complete(convert(value)),
            JobOutcome::Expired => RetainedPhase::Expired,
            JobOutcome::Invalidated => RetainedPhase::Invalidated,
        },
    }
}

fn display_summary<T>(
    step: JobStep<GroupPage<T>>,
    key: &str,
    render: fn(T) -> Vec<String>,
) -> Response {
    display(step, |p| {
        group_display(super::summary_table(p.rows, key, render), p.next)
    })
}

fn display_count(step: JobStep<u64>) -> Response {
    display(step, |count| scalar("count", Some(count.to_string())))
}

fn display_optional<T>(
    step: JobStep<Option<T>>,
    label: &str,
    render: impl FnOnce(T) -> String,
) -> Response {
    display(step, |value| scalar(label, value.map(render)))
}

fn scalar(label: &str, value: Option<String>) -> DisplayPage {
    DisplayPage {
        columns: vec![label.into()],
        rows: value.into_iter().map(|v| vec![v]).collect(),
        next: None,
    }
}

fn group_display(
    (columns, rows): (Vec<String>, Vec<Vec<String>>),
    next: Option<GroupCursor>,
) -> DisplayPage {
    DisplayPage {
        columns,
        rows,
        next: next.map(|cursor| cursor.to_bytes()),
    }
}

fn display_counts<K>(
    step: JobStep<GroupPage<GroupCount<K>>>,
    column: &str,
    key: fn(K) -> String,
) -> Response {
    display(step, |page| {
        group_display(super::count_table(page.rows, column, key), page.next)
    })
}

fn display_values<K, R>(
    step: JobStep<GroupPage<GroupValue<K, R>>>,
    columns: [&str; 2],
    key: fn(K) -> String,
    render: fn(R) -> String,
) -> Response {
    display(step, |page| {
        group_display(
            super::value_table(page.rows, &columns, key, render),
            page.next,
        )
    })
}

fn display_amounts(step: JobStep<GroupPage<AmountOnly>>) -> Response {
    display(step, |page| {
        let rows = page
            .rows
            .into_iter()
            .map(|r| vec![r.amount.to_string()])
            .collect();
        group_display((vec!["amount".into()], rows), page.next)
    })
}

fn display_blob_extremum(step: JobStep<Option<Optional>>) -> Response {
    display(step, |value| {
        scalar(
            "optional",
            value.and_then(|r| r.optional).map(|v| super::hex(&v)),
        )
    })
}

pub(super) fn resume_at(request: &RetainedResume, now: Timestamp) -> Result<Response, String> {
    let host = runtime();
    let db = open(&host);
    let mut jobs = open_jobs(&host);
    let handle = JobHandle::from_bytes(&request.handle).map_err(|e| e.to_string())?;
    let cursor =
        crate::queries::decode_group_cursor(request.after.as_deref()).map_err(|e| e.to_string())?;
    let resume = Resume {
        request,
        handle: &handle,
        now,
        cursor: cursor.as_ref(),
    };
    let result = match ConfiguredQuery::build(&db, &request.selection)? {
        ConfiguredQuery::Entry(selector, query) => {
            selector.resume(resume.query(query, selector.paging())?, &mut jobs, &resume)
        }
        ConfiguredQuery::Document(selector, query) => {
            selector.resume(resume.query(query, selector.paging())?, &mut jobs, &resume)
        }
        ConfiguredQuery::DecimalRow(selector, query) => {
            selector.resume(resume.query(query, selector.paging())?, &mut jobs, &resume)
        }
        ConfiguredQuery::BinaryObject(selector, query) => {
            selector.resume(resume.query(query, selector.paging())?, &mut jobs, &resume)
        }
    };
    result.map_err(|e| e.to_string())
}

type RetainedQuery<'a, E> = ic_db::RetainedQuery<'a, E, crate::Backing>;

struct Resume<'a> {
    request: &'a RetainedResume,
    handle: &'a JobHandle,
    now: Timestamp,
    cursor: Option<&'a GroupCursor>,
}

impl<'a> Resume<'a> {
    fn page<E: Entity, T, I>(
        &self,
        operation: ic_db::RetainedGroups<'a, E, crate::Backing, T, I>,
        jobs: &mut AggregateJobs,
    ) -> Result<JobStep<GroupPage<T>>, Error> {
        operation
            .page(self.request.page_size as usize, self.cursor)
            .resume(jobs, self.handle, self.request.sequence, self.now)
    }

    fn query<E: Entity>(
        &self,
        query: Query<'a, E>,
        paging: Paging,
    ) -> Result<RetainedQuery<'a, E>, String> {
        let query = query
            .work_limit(self.request.work as usize)
            .test_output_limit(self.request.bytes as usize);
        match paging {
            Paging::Scalar if self.cursor.is_some() => {
                Err("scalar aggregates have no page cursor".into())
            }
            _ => Ok(query.retained()),
        }
    }
}
