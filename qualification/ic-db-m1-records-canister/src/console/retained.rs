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
use ic_db_cli::fixture_codec::method;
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
// guard  : validates the private fixture request frame.
// limits : 64 KiB request, 64 KiB reply.
#[ic_platform_runtime::update(
    runtime = ic_platform_runtime,
    name = "aggregate_start",
    guard = crate::transport::admit::<{ method::AGGREGATE_START }>,
    decode = crate::transport::decode_timed::<_, { method::AGGREGATE_START }>,
    encode = crate::transport::encode::<_, { method::AGGREGATE_START }>,
    max_bytes = 65_536,
    on_error = crate::transport::endpoint_error
)]
fn aggregate_start((selection, time_ns): (Selection, u64)) -> Result<Vec<u8>, String> {
    start_at(&selection, crate::message_time(time_ns))
}

// aggregate_resume
// Advance the retained selection or read a completed result page.
// guard  : validates the private fixture request frame.
// limits : 64 KiB request, 64 KiB reply.
#[ic_platform_runtime::update(
    runtime = ic_platform_runtime,
    name = "aggregate_resume",
    guard = crate::transport::admit::<{ method::AGGREGATE_RESUME }>,
    decode = crate::transport::decode_timed::<_, { method::AGGREGATE_RESUME }>,
    encode = crate::transport::encode::<_, { method::AGGREGATE_RESUME }>,
    max_bytes = 65_536,
    on_error = crate::transport::endpoint_error
)]
fn aggregate_resume((request, time_ns): (RetainedResume, u64)) -> Result<Response, String> {
    resume_at(&request, crate::message_time(time_ns))
}

// aggregate_cancel
// Cancel the retained aggregate identified by the supplied handle.
// guard  : validates the private fixture request frame.
// limits : 64 KiB request, 64 KiB reply.
#[ic_platform_runtime::update(
    runtime = ic_platform_runtime,
    name = "aggregate_cancel",
    guard = crate::transport::admit::<{ method::AGGREGATE_CANCEL }>,
    decode = crate::transport::decode::<_, { method::AGGREGATE_CANCEL }>,
    encode = crate::transport::encode::<_, { method::AGGREGATE_CANCEL }>,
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
    ($name:ident, $immediate:ident for $entity:ident ($query:ident) {
        $($shape:ident { $($variant:ident $($mode:ident)? => $text:pat => $operation:expr => $render:expr;)+ })+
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

entity_selectors!(selectors);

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
