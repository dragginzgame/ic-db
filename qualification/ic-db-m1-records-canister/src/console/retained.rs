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

macro_rules! selectors {
    ($name:ident { $($shape:ident { $($variant:ident => $text:pat),+ $(,)? })+ }) => {
        #[derive(Clone, Copy, PartialEq, Eq)]
        enum $name { $($($variant,)+)+ }

        impl $name {
            fn paging(self) -> Paging {
                match self { $( $(Self::$variant)|+ => Paging::$shape, )+ }
            }

            fn parse(text: &FixtureSelect) -> Result<Self, Error> {
                match text.as_ref() {
                    $($($text => Ok(Self::$variant),)+)+
                    _ => Err(Error::InvalidQuery),
                }
            }
        }
    };
}

selectors! { EntrySelector {
    Scalar {
        Count => Scalar(Count, None),
        CountAmount => Scalar(Count, Some("amount")),
        DistinctCountAmount => Scalar(DistinctCount, Some("amount")),
        DistinctCountCategory => Scalar(DistinctCount, Some("category")),
        SumAmount => Scalar(Sum, Some("amount")),
        AvgAmount => Scalar(Avg, Some("amount")),
        MinAmount => Scalar(Min, Some("amount")),
        MaxAmount => Scalar(Max, Some("amount")),
    }
    Distinct {
        DistinctAmount => Scalar(Distinct, Some("amount")),
    }
    Grouped {
        CategoryCount => Grouped("category", Count, None),
        CategoryCountAmount => Grouped("category", Count, Some("amount")),
        CategoryDistinctCountAmount => Grouped("category", DistinctCount, Some("amount")),
        CategoryDistinctCountCategory => Grouped("category", DistinctCount, Some("category")),
        CategorySummaryAmount => Grouped("category", Summary, Some("amount")),
        CategorySumAmount => Grouped("category", Sum, Some("amount")),
        CategoryAvgAmount => Grouped("category", Avg, Some("amount")),
        CategoryMinAmount => Grouped("category", Min, Some("amount")),
        CategoryMaxAmount => Grouped("category", Max, Some("amount")),
    }
}}

selectors! { DecimalRowSelector {
    Scalar {
        CountValue => Scalar(Count, Some("value")),
        DistinctCountValue => Scalar(DistinctCount, Some("value")),
        CountMaybe => Scalar(Count, Some("maybe")),
        DistinctCountMaybe => Scalar(DistinctCount, Some("maybe")),
        Count => Scalar(Count, None),
        MinValue => Scalar(Min, Some("value")),
        MaxValue => Scalar(Max, Some("value")),
        MinMaybe => Scalar(Min, Some("maybe")),
        MaxMaybe => Scalar(Max, Some("maybe")),
        SumValue => Scalar(Sum, Some("value")),
        AvgValue => Scalar(Avg, Some("value")),
        SumMaybe => Scalar(Sum, Some("maybe")),
        AvgMaybe => Scalar(Avg, Some("maybe")),
    }
    Grouped {
        ZoneCountValue => Grouped("zone", Count, Some("value")),
        ZoneDistinctCountValue => Grouped("zone", DistinctCount, Some("value")),
        ZoneCountMaybe => Grouped("zone", Count, Some("maybe")),
        ZoneDistinctCountMaybe => Grouped("zone", DistinctCount, Some("maybe")),
        ZoneCount => Grouped("zone", Count, None),
        ZoneMinValue => Grouped("zone", Min, Some("value")),
        ZoneMaxValue => Grouped("zone", Max, Some("value")),
        ZoneMinMaybe => Grouped("zone", Min, Some("maybe")),
        ZoneMaxMaybe => Grouped("zone", Max, Some("maybe")),
        ZoneSummaryValue => Grouped("zone", Summary, Some("value")),
        ZoneSummaryMaybe => Grouped("zone", Summary, Some("maybe")),
        ZoneSumValue => Grouped("zone", Sum, Some("value")),
        ZoneAvgValue => Grouped("zone", Avg, Some("value")),
        ZoneSumMaybe => Grouped("zone", Sum, Some("maybe")),
        ZoneAvgMaybe => Grouped("zone", Avg, Some("maybe")),
    }
}}

selectors! { DocumentSelector {
    Scalar {
        Count => Scalar(Count, None),
        CountNote => Scalar(Count, Some("note")),
        CountPriority => Scalar(Count, Some("priority")),
        DistinctCountNote => Scalar(DistinctCount, Some("note")),
        MinNote => Scalar(Min, Some("note")),
        MaxNote => Scalar(Max, Some("note")),
        MinPriority => Scalar(Min, Some("priority")),
        MaxPriority => Scalar(Max, Some("priority")),
        SumPriority => Scalar(Sum, Some("priority")),
        SumScore => Scalar(Sum, Some("score")),
    }
    Grouped {
        EntryIdCount => Grouped("entry_id", Count, None),
        EntryIdCountNote => Grouped("entry_id", Count, Some("note")),
        EntryIdCountPriority => Grouped("entry_id", Count, Some("priority")),
        EntryIdDistinctCountNote => Grouped("entry_id", DistinctCount, Some("note")),
        EntryIdMinNote => Grouped("entry_id", Min, Some("note")),
        EntryIdMaxNote => Grouped("entry_id", Max, Some("note")),
        EntryIdMinPriority => Grouped("entry_id", Min, Some("priority")),
        EntryIdMaxPriority => Grouped("entry_id", Max, Some("priority")),
        EntryIdSumPriority => Grouped("entry_id", Sum, Some("priority")),
        EntryIdSumScore => Grouped("entry_id", Sum, Some("score")),
    }
}}

selectors! { BinaryObjectSelector {
    Scalar {
        Count => Scalar(Count, None),
        CountPayload => Scalar(Count, Some("payload")),
        CountOptional => Scalar(Count, Some("optional")),
        DistinctCountPayload => Scalar(DistinctCount, Some("payload")),
        DistinctCountOptional => Scalar(DistinctCount, Some("optional")),
        MinPayload => Scalar(Min, Some("payload")),
        MaxPayload => Scalar(Max, Some("payload")),
        MinOptional => Scalar(Min, Some("optional")),
        MaxOptional => Scalar(Max, Some("optional")),
    }
    Grouped {
        PayloadCount => Grouped("payload", Count, None),
        PayloadCountOptional => Grouped("payload", Count, Some("optional")),
        OptionalCount => Grouped("optional", Count, None),
        OptionalCountOptional => Grouped("optional", Count, Some("optional")),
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

fn values<K, R>(
    page: GroupPage<GroupValue<K, R>>,
    columns: [&str; 2],
    key: fn(K) -> String,
    render: fn(R) -> String,
) -> DisplayPage {
    group_display(
        super::value_table(page.rows, &columns, key, render),
        page.next,
    )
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

impl EntrySelector {
    fn start(
        self,
        query: Query<'_, Entry>,
        jobs: &mut AggregateJobs,
        now: Timestamp,
        expires: Timestamp,
    ) -> Result<JobHandle, Error> {
        let query = query.retained();
        match self {
            Self::Count => query.count().start(jobs, now, expires),
            Self::CountAmount => query.count_field("amount").start(jobs, now, expires),
            Self::DistinctAmount => query.distinct::<AmountOnly>().start(jobs, now, expires),
            Self::DistinctCountAmount => query
                .count_distinct::<AmountOnly>()
                .start(jobs, now, expires),
            Self::DistinctCountCategory => query
                .count_distinct::<CategoryOnly>()
                .start(jobs, now, expires),
            Self::SumAmount => query.sum::<TotalAmount>().start(jobs, now, expires),
            Self::AvgAmount => query.avg::<AverageAmount>().start(jobs, now, expires),
            Self::MinAmount => query.min::<AmountOnly>().start(jobs, now, expires),
            Self::MaxAmount => query.max::<AmountOnly>().start(jobs, now, expires),
            Self::CategoryCount => query
                .group_count::<CategoryOnly>()
                .start(jobs, now, expires),
            Self::CategoryCountAmount => query
                .group_count_field::<CategoryOnly>("amount")
                .start(jobs, now, expires),
            Self::CategoryDistinctCountAmount => query
                .group_count_distinct::<CategoryOnly, AmountOnly>()
                .start(jobs, now, expires),
            Self::CategoryDistinctCountCategory => query
                .group_count_distinct::<CategoryOnly, CategoryOnly>()
                .start(jobs, now, expires),
            Self::CategorySummaryAmount => query
                .group_summary::<CategoryOnly, TotalAmount, AverageAmount>()
                .start(jobs, now, expires),
            Self::CategorySumAmount => query
                .group_sum::<CategoryOnly, TotalAmount>()
                .start(jobs, now, expires),
            Self::CategoryAvgAmount => query
                .group_avg::<CategoryOnly, AverageAmount>()
                .start(jobs, now, expires),
            Self::CategoryMinAmount => query
                .group_min::<CategoryOnly, AmountOnly>()
                .start(jobs, now, expires),
            Self::CategoryMaxAmount => query
                .group_max::<CategoryOnly, AmountOnly>()
                .start(jobs, now, expires),
        }
    }

    fn resume<'a>(
        self,
        query: RetainedQuery<'a, Entry>,
        jobs: &mut AggregateJobs,
        resume: &Resume<'a>,
    ) -> Result<Response, Error> {
        let (handle, sequence, now) = (resume.handle, resume.request.sequence, resume.now);
        match self {
            Self::Count => query
                .count()
                .resume(jobs, handle, sequence, now)
                .map(display_count),
            Self::CountAmount => query
                .count_field("amount")
                .resume(jobs, handle, sequence, now)
                .map(display_count),
            Self::DistinctAmount => resume.page(query.distinct::<AmountOnly>(), jobs).map(|s| {
                display(s, |p| {
                    let rows = p
                        .rows
                        .into_iter()
                        .map(|r| vec![r.amount.to_string()])
                        .collect();
                    group_display((vec!["amount".into()], rows), p.next)
                })
            }),
            Self::DistinctCountAmount => query
                .count_distinct::<AmountOnly>()
                .resume(jobs, handle, sequence, now)
                .map(display_count),
            Self::DistinctCountCategory => query
                .count_distinct::<CategoryOnly>()
                .resume(jobs, handle, sequence, now)
                .map(display_count),
            Self::SumAmount => query
                .sum::<TotalAmount>()
                .resume(jobs, handle, sequence, now)
                .map(|s| display_optional(s, "amount", |r| r.amount.to_string())),
            Self::AvgAmount => query
                .avg::<AverageAmount>()
                .resume(jobs, handle, sequence, now)
                .map(|s| display_optional(s, "amount", |r| r.amount.to_string())),
            Self::MinAmount => query
                .min::<AmountOnly>()
                .resume(jobs, handle, sequence, now)
                .map(|s| display_optional(s, "amount", |r| r.amount.to_string())),
            Self::MaxAmount => query
                .max::<AmountOnly>()
                .resume(jobs, handle, sequence, now)
                .map(|s| display_optional(s, "amount", |r| r.amount.to_string())),
            Self::CategoryCount => resume
                .page(query.group_count::<CategoryOnly>(), jobs)
                .map(|s| display_counts(s, "category", |k| k.category.to_string())),
            Self::CategoryCountAmount => resume
                .page(query.group_count_field::<CategoryOnly>("amount"), jobs)
                .map(|s| display_counts(s, "category", |k| k.category.to_string())),
            Self::CategoryDistinctCountAmount => resume
                .page(
                    query.group_count_distinct::<CategoryOnly, AmountOnly>(),
                    jobs,
                )
                .map(|s| display_counts(s, "category", |k| k.category.to_string())),
            Self::CategoryDistinctCountCategory => resume
                .page(
                    query.group_count_distinct::<CategoryOnly, CategoryOnly>(),
                    jobs,
                )
                .map(|s| display_counts(s, "category", |k| k.category.to_string())),
            Self::CategorySummaryAmount => resume
                .page(
                    query.group_summary::<CategoryOnly, TotalAmount, AverageAmount>(),
                    jobs,
                )
                .map(|s| display_summary(s, "category", super::entry_summary_row)),
            Self::CategorySumAmount => resume
                .page(query.group_sum::<CategoryOnly, TotalAmount>(), jobs)
                .map(|s| {
                    display(s, |p| {
                        values(
                            p,
                            ["category", "amount"],
                            |k| k.category.to_string(),
                            |r| r.amount.to_string(),
                        )
                    })
                }),
            Self::CategoryAvgAmount => resume
                .page(query.group_avg::<CategoryOnly, AverageAmount>(), jobs)
                .map(|s| {
                    display(s, |p| {
                        values(
                            p,
                            ["category", "amount"],
                            |k| k.category.to_string(),
                            |r| r.amount.to_string(),
                        )
                    })
                }),
            Self::CategoryMinAmount => resume
                .page(query.group_min::<CategoryOnly, AmountOnly>(), jobs)
                .map(|s| {
                    display(s, |p| {
                        values(
                            p,
                            ["category", "amount"],
                            |k| k.category.to_string(),
                            |r| r.amount.to_string(),
                        )
                    })
                }),
            Self::CategoryMaxAmount => resume
                .page(query.group_max::<CategoryOnly, AmountOnly>(), jobs)
                .map(|s| {
                    display(s, |p| {
                        values(
                            p,
                            ["category", "amount"],
                            |k| k.category.to_string(),
                            |r| r.amount.to_string(),
                        )
                    })
                }),
        }
    }
}

impl DocumentSelector {
    fn start(
        self,
        query: Query<'_, Document>,
        jobs: &mut AggregateJobs,
        now: Timestamp,
        expires: Timestamp,
    ) -> Result<JobHandle, Error> {
        let query = query.retained();
        match self {
            Self::Count => query.count().start(jobs, now, expires),
            Self::CountNote => query.count_field("note").start(jobs, now, expires),
            Self::CountPriority => query.count_field("priority").start(jobs, now, expires),
            Self::DistinctCountNote => query.count_distinct::<NoteOnly>().start(jobs, now, expires),
            Self::MinNote => query.min::<NoteOnly>().start(jobs, now, expires),
            Self::MaxNote => query.max::<NoteOnly>().start(jobs, now, expires),
            Self::MinPriority => query.min::<PriorityOnly>().start(jobs, now, expires),
            Self::MaxPriority => query.max::<PriorityOnly>().start(jobs, now, expires),
            Self::SumPriority => query.sum::<TotalPriority>().start(jobs, now, expires),
            Self::SumScore => query.sum::<TotalScore>().start(jobs, now, expires),
            Self::EntryIdCount => query.group_count::<EntryIdOnly>().start(jobs, now, expires),
            Self::EntryIdCountNote => query
                .group_count_field::<EntryIdOnly>("note")
                .start(jobs, now, expires),
            Self::EntryIdCountPriority => query
                .group_count_field::<EntryIdOnly>("priority")
                .start(jobs, now, expires),
            Self::EntryIdDistinctCountNote => query
                .group_count_distinct::<EntryIdOnly, NoteOnly>()
                .start(jobs, now, expires),
            Self::EntryIdMinNote => query
                .group_min::<EntryIdOnly, NoteOnly>()
                .start(jobs, now, expires),
            Self::EntryIdMaxNote => query
                .group_max::<EntryIdOnly, NoteOnly>()
                .start(jobs, now, expires),
            Self::EntryIdMinPriority => query
                .group_min::<EntryIdOnly, PriorityOnly>()
                .start(jobs, now, expires),
            Self::EntryIdMaxPriority => query
                .group_max::<EntryIdOnly, PriorityOnly>()
                .start(jobs, now, expires),
            Self::EntryIdSumPriority => query
                .group_sum::<EntryIdOnly, TotalPriority>()
                .start(jobs, now, expires),
            Self::EntryIdSumScore => query
                .group_sum::<EntryIdOnly, TotalScore>()
                .start(jobs, now, expires),
        }
    }

    fn resume(
        self,
        query: RetainedQuery<'_, Document>,
        jobs: &mut AggregateJobs,
        resume: &Resume<'_>,
    ) -> Result<Response, Error> {
        let (handle, sequence, now) = (resume.handle, resume.request.sequence, resume.now);
        match self {
            Self::Count => query
                .count()
                .resume(jobs, handle, sequence, now)
                .map(display_count),
            Self::CountNote => query
                .count_field("note")
                .resume(jobs, handle, sequence, now)
                .map(display_count),
            Self::CountPriority => query
                .count_field("priority")
                .resume(jobs, handle, sequence, now)
                .map(display_count),
            Self::DistinctCountNote => query
                .count_distinct::<NoteOnly>()
                .resume(jobs, handle, sequence, now)
                .map(display_count),
            Self::MinNote => query
                .min::<NoteOnly>()
                .resume(jobs, handle, sequence, now)
                .map(|s| display_optional(s, "note", |r| optional(r.note))),
            Self::MaxNote => query
                .max::<NoteOnly>()
                .resume(jobs, handle, sequence, now)
                .map(|s| display_optional(s, "note", |r| optional(r.note))),
            Self::MinPriority => query
                .min::<PriorityOnly>()
                .resume(jobs, handle, sequence, now)
                .map(|s| display_optional(s, "priority", |r| optional(r.priority))),
            Self::MaxPriority => query
                .max::<PriorityOnly>()
                .resume(jobs, handle, sequence, now)
                .map(|s| display_optional(s, "priority", |r| optional(r.priority))),
            Self::SumPriority => query
                .sum::<TotalPriority>()
                .resume(jobs, handle, sequence, now)
                .map(|s| display_optional(s, "priority", |r| optional(r.priority))),
            Self::SumScore => query
                .sum::<TotalScore>()
                .resume(jobs, handle, sequence, now)
                .map(|s| display_optional(s, "score", |r| r.score.to_string())),
            Self::EntryIdCount => resume
                .page(query.group_count::<EntryIdOnly>(), jobs)
                .map(|s| display_counts(s, "entry_id", |k| k.entry_id.to_string())),
            Self::EntryIdCountNote => resume
                .page(query.group_count_field::<EntryIdOnly>("note"), jobs)
                .map(|s| display_counts(s, "entry_id", |k| k.entry_id.to_string())),
            Self::EntryIdCountPriority => resume
                .page(query.group_count_field::<EntryIdOnly>("priority"), jobs)
                .map(|s| display_counts(s, "entry_id", |k| k.entry_id.to_string())),
            Self::EntryIdDistinctCountNote => resume
                .page(query.group_count_distinct::<EntryIdOnly, NoteOnly>(), jobs)
                .map(|s| display_counts(s, "entry_id", |k| k.entry_id.to_string())),
            Self::EntryIdMinNote => resume
                .page(query.group_min::<EntryIdOnly, NoteOnly>(), jobs)
                .map(|s| {
                    display(s, |p| {
                        values(
                            p,
                            ["entry_id", "note"],
                            |k| k.entry_id.to_string(),
                            |r| optional(r.note),
                        )
                    })
                }),
            Self::EntryIdMaxNote => resume
                .page(query.group_max::<EntryIdOnly, NoteOnly>(), jobs)
                .map(|s| {
                    display(s, |p| {
                        values(
                            p,
                            ["entry_id", "note"],
                            |k| k.entry_id.to_string(),
                            |r| optional(r.note),
                        )
                    })
                }),
            Self::EntryIdMinPriority => resume
                .page(query.group_min::<EntryIdOnly, PriorityOnly>(), jobs)
                .map(|s| {
                    display(s, |p| {
                        values(
                            p,
                            ["entry_id", "priority"],
                            |k| k.entry_id.to_string(),
                            |r| optional(r.priority),
                        )
                    })
                }),
            Self::EntryIdMaxPriority => resume
                .page(query.group_max::<EntryIdOnly, PriorityOnly>(), jobs)
                .map(|s| {
                    display(s, |p| {
                        values(
                            p,
                            ["entry_id", "priority"],
                            |k| k.entry_id.to_string(),
                            |r| optional(r.priority),
                        )
                    })
                }),
            Self::EntryIdSumPriority => resume
                .page(query.group_sum::<EntryIdOnly, TotalPriority>(), jobs)
                .map(|s| {
                    display(s, |p| {
                        values(
                            p,
                            ["entry_id", "priority"],
                            |k| k.entry_id.to_string(),
                            |r| optional(r.priority),
                        )
                    })
                }),
            Self::EntryIdSumScore => resume
                .page(query.group_sum::<EntryIdOnly, TotalScore>(), jobs)
                .map(|s| {
                    display(s, |p| {
                        values(
                            p,
                            ["entry_id", "score"],
                            |k| k.entry_id.to_string(),
                            |r| r.score.to_string(),
                        )
                    })
                }),
        }
    }
}

impl DecimalRowSelector {
    fn start(
        self,
        query: Query<'_, DecimalRow>,
        jobs: &mut AggregateJobs,
        now: Timestamp,
        expires: Timestamp,
    ) -> Result<JobHandle, Error> {
        let query = query.retained();
        match self {
            Self::CountValue => query.count_field("value").start(jobs, now, expires),
            Self::DistinctCountValue => query
                .count_distinct::<TotalDecimal>()
                .start(jobs, now, expires),
            Self::ZoneCountValue => query
                .group_count_field::<ZoneOnly>("value")
                .start(jobs, now, expires),
            Self::ZoneDistinctCountValue => query
                .group_count_distinct::<ZoneOnly, TotalDecimal>()
                .start(jobs, now, expires),
            Self::CountMaybe => query.count_field("maybe").start(jobs, now, expires),
            Self::DistinctCountMaybe => query
                .count_distinct::<OptionalDecimal>()
                .start(jobs, now, expires),
            Self::ZoneCountMaybe => query
                .group_count_field::<ZoneOnly>("maybe")
                .start(jobs, now, expires),
            Self::ZoneDistinctCountMaybe => query
                .group_count_distinct::<ZoneOnly, OptionalDecimal>()
                .start(jobs, now, expires),
            Self::Count => query.count().start(jobs, now, expires),
            Self::ZoneCount => query.group_count::<ZoneOnly>().start(jobs, now, expires),
            Self::MinValue => query.min::<TotalDecimal>().start(jobs, now, expires),
            Self::ZoneMinValue => query
                .group_min::<ZoneOnly, TotalDecimal>()
                .start(jobs, now, expires),
            Self::MaxValue => query.max::<TotalDecimal>().start(jobs, now, expires),
            Self::ZoneMaxValue => query
                .group_max::<ZoneOnly, TotalDecimal>()
                .start(jobs, now, expires),
            Self::MinMaybe => query.min::<OptionalDecimal>().start(jobs, now, expires),
            Self::ZoneMinMaybe => query
                .group_min::<ZoneOnly, OptionalDecimal>()
                .start(jobs, now, expires),
            Self::MaxMaybe => query.max::<OptionalDecimal>().start(jobs, now, expires),
            Self::ZoneMaxMaybe => query
                .group_max::<ZoneOnly, OptionalDecimal>()
                .start(jobs, now, expires),
            Self::SumValue => query.sum::<TotalDecimal>().start(jobs, now, expires),
            Self::ZoneSummaryValue => query
                .group_summary::<ZoneOnly, TotalDecimal, TotalDecimal>()
                .start(jobs, now, expires),
            Self::ZoneSummaryMaybe => query
                .group_summary::<ZoneOnly, OptionalDecimal, OptionalDecimal>()
                .start(jobs, now, expires),
            Self::ZoneSumValue => query
                .group_sum::<ZoneOnly, TotalDecimal>()
                .start(jobs, now, expires),
            Self::AvgValue => query.avg::<TotalDecimal>().start(jobs, now, expires),
            Self::ZoneAvgValue => query
                .group_avg::<ZoneOnly, TotalDecimal>()
                .start(jobs, now, expires),
            Self::SumMaybe => query.sum::<OptionalDecimal>().start(jobs, now, expires),
            Self::ZoneSumMaybe => query
                .group_sum::<ZoneOnly, OptionalDecimal>()
                .start(jobs, now, expires),
            Self::AvgMaybe => query.avg::<OptionalDecimal>().start(jobs, now, expires),
            Self::ZoneAvgMaybe => query
                .group_avg::<ZoneOnly, OptionalDecimal>()
                .start(jobs, now, expires),
        }
    }

    fn resume(
        self,
        query: RetainedQuery<'_, DecimalRow>,
        jobs: &mut AggregateJobs,
        resume: &Resume<'_>,
    ) -> Result<Response, Error> {
        let (handle, sequence, now) = (resume.handle, resume.request.sequence, resume.now);
        let value = |s| display_optional(s, "value", |r: TotalDecimal| r.value.to_string());
        let zone_value = |s| {
            display(s, |p| {
                values(
                    p,
                    ["zone", "value"],
                    |k: ZoneOnly| k.zone.to_string(),
                    |r: TotalDecimal| r.value.to_string(),
                )
            })
        };
        let maybe = |s| display_optional(s, "maybe", |r: OptionalDecimal| optional(r.maybe));
        let zone_maybe = |s| {
            display(s, |p| {
                values(
                    p,
                    ["zone", "maybe"],
                    |k: ZoneOnly| k.zone.to_string(),
                    |r: OptionalDecimal| optional(r.maybe),
                )
            })
        };
        match self {
            Self::ZoneSummaryValue => resume
                .page(
                    query.group_summary::<ZoneOnly, TotalDecimal, TotalDecimal>(),
                    jobs,
                )
                .map(|s| display_summary(s, "zone", super::decimal_summary_row)),
            Self::ZoneSummaryMaybe => resume
                .page(
                    query.group_summary::<ZoneOnly, OptionalDecimal, OptionalDecimal>(),
                    jobs,
                )
                .map(|s| display_summary(s, "zone", super::optional_summary_row)),
            Self::CountValue => query
                .count_field("value")
                .resume(jobs, handle, sequence, now)
                .map(display_count),
            Self::DistinctCountValue => query
                .count_distinct::<TotalDecimal>()
                .resume(jobs, handle, sequence, now)
                .map(display_count),
            Self::ZoneCountValue => resume
                .page(query.group_count_field::<ZoneOnly>("value"), jobs)
                .map(|s| display_counts(s, "zone", |k| k.zone.to_string())),
            Self::ZoneDistinctCountValue => resume
                .page(query.group_count_distinct::<ZoneOnly, TotalDecimal>(), jobs)
                .map(|s| display_counts(s, "zone", |k| k.zone.to_string())),
            Self::CountMaybe => query
                .count_field("maybe")
                .resume(jobs, handle, sequence, now)
                .map(display_count),
            Self::DistinctCountMaybe => query
                .count_distinct::<OptionalDecimal>()
                .resume(jobs, handle, sequence, now)
                .map(display_count),
            Self::ZoneCountMaybe => resume
                .page(query.group_count_field::<ZoneOnly>("maybe"), jobs)
                .map(|s| display_counts(s, "zone", |k| k.zone.to_string())),
            Self::ZoneDistinctCountMaybe => resume
                .page(
                    query.group_count_distinct::<ZoneOnly, OptionalDecimal>(),
                    jobs,
                )
                .map(|s| display_counts(s, "zone", |k| k.zone.to_string())),
            Self::Count => query
                .count()
                .resume(jobs, handle, sequence, now)
                .map(display_count),
            Self::ZoneCount => resume
                .page(query.group_count::<ZoneOnly>(), jobs)
                .map(|s| display_counts(s, "zone", |k| k.zone.to_string())),
            Self::SumValue => query
                .sum::<TotalDecimal>()
                .resume(jobs, handle, sequence, now)
                .map(value),
            Self::AvgValue => query
                .avg::<TotalDecimal>()
                .resume(jobs, handle, sequence, now)
                .map(value),
            Self::MinValue => query
                .min::<TotalDecimal>()
                .resume(jobs, handle, sequence, now)
                .map(value),
            Self::MaxValue => query
                .max::<TotalDecimal>()
                .resume(jobs, handle, sequence, now)
                .map(value),
            Self::ZoneSumValue => resume
                .page(query.group_sum::<ZoneOnly, TotalDecimal>(), jobs)
                .map(zone_value),
            Self::ZoneAvgValue => resume
                .page(query.group_avg::<ZoneOnly, TotalDecimal>(), jobs)
                .map(zone_value),
            Self::ZoneMinValue => resume
                .page(query.group_min::<ZoneOnly, TotalDecimal>(), jobs)
                .map(zone_value),
            Self::ZoneMaxValue => resume
                .page(query.group_max::<ZoneOnly, TotalDecimal>(), jobs)
                .map(zone_value),
            Self::SumMaybe => query
                .sum::<OptionalDecimal>()
                .resume(jobs, handle, sequence, now)
                .map(maybe),
            Self::AvgMaybe => query
                .avg::<OptionalDecimal>()
                .resume(jobs, handle, sequence, now)
                .map(maybe),
            Self::MinMaybe => query
                .min::<OptionalDecimal>()
                .resume(jobs, handle, sequence, now)
                .map(maybe),
            Self::MaxMaybe => query
                .max::<OptionalDecimal>()
                .resume(jobs, handle, sequence, now)
                .map(maybe),
            Self::ZoneSumMaybe => resume
                .page(query.group_sum::<ZoneOnly, OptionalDecimal>(), jobs)
                .map(zone_maybe),
            Self::ZoneAvgMaybe => resume
                .page(query.group_avg::<ZoneOnly, OptionalDecimal>(), jobs)
                .map(zone_maybe),
            Self::ZoneMinMaybe => resume
                .page(query.group_min::<ZoneOnly, OptionalDecimal>(), jobs)
                .map(zone_maybe),
            Self::ZoneMaxMaybe => resume
                .page(query.group_max::<ZoneOnly, OptionalDecimal>(), jobs)
                .map(zone_maybe),
        }
    }
}

impl BinaryObjectSelector {
    fn start(
        self,
        query: Query<'_, BinaryObject>,
        jobs: &mut AggregateJobs,
        now: Timestamp,
        expires: Timestamp,
    ) -> Result<JobHandle, Error> {
        let query = query.retained();
        match self {
            Self::Count => query.count().start(jobs, now, expires),
            Self::CountPayload | Self::CountOptional => query
                .count_field(if self == Self::CountPayload {
                    "payload"
                } else {
                    "optional"
                })
                .start(jobs, now, expires),
            Self::DistinctCountPayload => {
                query.count_distinct::<Payload>().start(jobs, now, expires)
            }
            Self::DistinctCountOptional => {
                query.count_distinct::<Optional>().start(jobs, now, expires)
            }
            Self::MinPayload => query.min::<Payload>().start(jobs, now, expires),
            Self::MaxPayload => query.max::<Payload>().start(jobs, now, expires),
            Self::MinOptional => query.min::<Optional>().start(jobs, now, expires),
            Self::MaxOptional => query.max::<Optional>().start(jobs, now, expires),
            Self::PayloadCount => query.group_count::<Payload>().start(jobs, now, expires),
            Self::PayloadCountOptional => query
                .group_count_field::<Payload>("optional")
                .start(jobs, now, expires),
            Self::OptionalCount => query.group_count::<Optional>().start(jobs, now, expires),
            Self::OptionalCountOptional => query
                .group_count_field::<Optional>("optional")
                .start(jobs, now, expires),
        }
    }

    fn resume(
        self,
        query: RetainedQuery<'_, BinaryObject>,
        jobs: &mut AggregateJobs,
        resume: &Resume<'_>,
    ) -> Result<Response, Error> {
        let (handle, sequence, now) = (resume.handle, resume.request.sequence, resume.now);
        match self {
            Self::Count => query
                .count()
                .resume(jobs, handle, sequence, now)
                .map(display_count),
            Self::CountPayload | Self::CountOptional => query
                .count_field(if self == Self::CountPayload {
                    "payload"
                } else {
                    "optional"
                })
                .resume(jobs, handle, sequence, now)
                .map(display_count),
            Self::DistinctCountPayload => query
                .count_distinct::<Payload>()
                .resume(jobs, handle, sequence, now)
                .map(display_count),
            Self::DistinctCountOptional => query
                .count_distinct::<Optional>()
                .resume(jobs, handle, sequence, now)
                .map(display_count),
            Self::MinPayload | Self::MaxPayload => {
                let step = if self == Self::MinPayload {
                    query.min::<Payload>().resume(jobs, handle, sequence, now)
                } else {
                    query.max::<Payload>().resume(jobs, handle, sequence, now)
                };

                step.map(|s| display_optional(s, "payload", |r| super::hex(&r.payload)))
            }
            Self::MinOptional | Self::MaxOptional => {
                let step = if self == Self::MinOptional {
                    query.min::<Optional>().resume(jobs, handle, sequence, now)
                } else {
                    query.max::<Optional>().resume(jobs, handle, sequence, now)
                };

                step.map(|s| {
                    display(s, |v| {
                        scalar(
                            "optional",
                            v.and_then(|r| r.optional).map(|v| super::hex(&v)),
                        )
                    })
                })
            }
            Self::PayloadCount => resume
                .page(query.group_count::<Payload>(), jobs)
                .map(|s| display_counts(s, "payload", |k| super::hex(&k.payload))),
            Self::PayloadCountOptional => resume
                .page(query.group_count_field::<Payload>("optional"), jobs)
                .map(|s| display_counts(s, "payload", |k| super::hex(&k.payload))),
            Self::OptionalCount => resume
                .page(query.group_count::<Optional>(), jobs)
                .map(|s| display_counts(s, "optional", |k| blob::optional_hex(k.optional))),
            Self::OptionalCountOptional => resume
                .page(query.group_count_field::<Optional>("optional"), jobs)
                .map(|s| display_counts(s, "optional", |k| blob::optional_hex(k.optional))),
        }
    }
}
