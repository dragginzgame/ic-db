//! Typed aggregate selections. Planning and progress are performed at the terminal.
use super::super::{
    Completed, CountInput, Extremum, GroupCount, GroupSummary, GroupValue, Reducer, ReductionPlan,
    decode_group_count, decode_group_value, decode_record,
    numeric::{Operation, decode_summary},
};
use super::Query;
use super::{
    AggregateJobs, GroupCursor, GroupPage, JobHandle, JobStep, ResumePoint, grouped::GroupJob,
    pages::PageRequest,
};
use crate::{Entity, Error, RetainedQuery, Timestamp, Value};
use ic_storage::Memory;
use std::marker::PhantomData;

/// Exact retained count of rows, present fields or distinct keys.
#[must_use]
pub struct RetainedCount<'a, E, M: Memory> {
    query: Query<'a, E, M>,
    input: CountInput<'a>,
}

/// Exact retained scalar aggregate with result record R.
/// Scalar results have no page cursor.
/// ```compile_fail
/// fn paged<E: ic_db::Entity, R: ic_db::Value>(query: ic_db::Query<'_, E>) {
///     query.retained().min::<R>().page(1, None);
/// }
/// ```
#[must_use]
pub struct RetainedValue<'a, E, M: Memory, R> {
    query: Query<'a, E, M>,
    plan: fn(&Query<'a, E, M>) -> Result<ReductionPlan<'a>, Error>,
    result: PhantomData<fn() -> R>,
}

type GroupPlan<'a, E, M, I> = fn(&Query<'a, E, M>, I) -> Result<GroupJob<'a>, Error>;

/// Retained group or distinct-key result, optionally paged on resume.
#[must_use]
pub struct RetainedGroups<'a, E, M: Memory, T, I = ()> {
    query: Query<'a, E, M>,
    input: I,
    plan: GroupPlan<'a, E, M, I>,
    page: Option<PageRequest<'a>>,
    decode: fn(&[u8], Completed) -> Result<T, Error>,
}

impl<'a, E: Entity, M: Memory> RetainedQuery<'a, E, M> {
    /// Count matching rows across advances.
    pub fn count(self) -> RetainedCount<'a, E, M> {
        RetainedCount {
            query: self.query,
            input: CountInput::Rows,
        }
    }

    /// Count present values in a field across advances.
    pub fn count_field(self, field: &'a str) -> RetainedCount<'a, E, M> {
        RetainedCount {
            query: self.query,
            input: CountInput::Field(field),
        }
    }

    /// Count distinct projected keys across advances.
    pub fn count_distinct<K: Value>(self) -> RetainedCount<'a, E, M> {
        RetainedCount {
            query: self.query,
            input: CountInput::Distinct(K::definition()),
        }
    }

    /// Select the retained equivalent of [`Query::min`].
    pub fn min<R: Value>(self) -> RetainedValue<'a, E, M, R> {
        RetainedValue {
            query: self.query,
            plan: |q| q.extremum_plan::<R>(Extremum::Min),
            result: PhantomData,
        }
    }

    /// Select the retained equivalent of [`Query::max`].
    pub fn max<R: Value>(self) -> RetainedValue<'a, E, M, R> {
        RetainedValue {
            query: self.query,
            plan: |q| q.extremum_plan::<R>(Extremum::Max),
            result: PhantomData,
        }
    }

    /// Select the retained equivalent of [`Query::sum`].
    pub fn sum<R: Value>(self) -> RetainedValue<'a, E, M, R> {
        RetainedValue {
            query: self.query,
            plan: |q| q.numeric_plan::<R>(None, Operation::Sum),
            result: PhantomData,
        }
    }

    /// Select the retained equivalent of [`Query::avg`].
    pub fn avg<R: Value>(self) -> RetainedValue<'a, E, M, R> {
        RetainedValue {
            query: self.query,
            plan: |q| q.numeric_plan::<R>(None, Operation::Average),
            result: PhantomData,
        }
    }
    fn groups<T, I>(
        self,
        input: I,
        plan: GroupPlan<'a, E, M, I>,
        decode: fn(&[u8], Completed) -> Result<T, Error>,
    ) -> RetainedGroups<'a, E, M, T, I> {
        RetainedGroups {
            query: self.query,
            input,
            page: None,
            plan,
            decode,
        }
    }

    /// Enumerate distinct projected keys. Use `page` for the per-call size and cursor.
    /// A custom query row limit is ambiguous for enumeration and refuses at the terminal.
    pub fn distinct<K: Value>(self) -> RetainedGroups<'a, E, M, K> {
        self.groups(
            (),
            |q, ()| {
                let plan = q.aggregate_plan(Some(K::definition()), true)?;
                if q.request.rows != crate::store::MAX_PAGE_ROWS {
                    return Err(Error::InvalidQuery);
                }
                q.retained_groups(plan, Reducer::Keys(0), None, None)
            },
            |bytes, value| match value {
                Completed::Key => decode_record(bytes),
                _ => Err(Error::Corrupt),
            },
        )
    }

    /// Select the retained equivalent of [`Query::group_count`].
    pub fn group_count<K: Value>(self) -> RetainedGroups<'a, E, M, GroupCount<K>> {
        self.groups(
            (),
            |q, ()| q.group_count_job::<K>(CountInput::Rows),
            decode_group_count,
        )
    }

    /// Select the retained equivalent of [`Query::group_count_field`].
    pub fn group_count_field<K: Value>(
        self,
        field: &'a str,
    ) -> RetainedGroups<'a, E, M, GroupCount<K>, &'a str> {
        self.groups(
            field,
            |q, field| q.group_count_job::<K>(CountInput::Field(field)),
            decode_group_count,
        )
    }

    /// Select the retained equivalent of [`Query::group_count_distinct`].
    pub fn group_count_distinct<K: Value, R: Value>(
        self,
    ) -> RetainedGroups<'a, E, M, GroupCount<K>> {
        self.groups(
            (),
            |q, ()| q.group_count_job::<K>(CountInput::Distinct(R::definition())),
            decode_group_count,
        )
    }

    /// Select the retained equivalent of [`Query::group_summary`].
    pub fn group_summary<K: Value, S: Value, A: Value>(
        self,
    ) -> RetainedGroups<'a, E, M, GroupSummary<K, S, A>> {
        self.groups((), |q, ()| q.summary_job::<K, S, A>(), decode_summary)
    }

    /// Select the retained equivalent of [`Query::group_min`].
    pub fn group_min<K: Value, R: Value>(self) -> RetainedGroups<'a, E, M, GroupValue<K, R>> {
        self.groups(
            (),
            |q, ()| {
                let admitted = q.group_extremum_plan::<K, R>(Extremum::Min)?;
                q.retained_groups(admitted.plan, admitted.reducer, None, None)
            },
            decode_group_value,
        )
    }

    /// Select the retained equivalent of [`Query::group_max`].
    pub fn group_max<K: Value, R: Value>(self) -> RetainedGroups<'a, E, M, GroupValue<K, R>> {
        self.groups(
            (),
            |q, ()| {
                let admitted = q.group_extremum_plan::<K, R>(Extremum::Max)?;
                q.retained_groups(admitted.plan, admitted.reducer, None, None)
            },
            decode_group_value,
        )
    }

    /// Select the retained equivalent of [`Query::group_sum`].
    pub fn group_sum<K: Value, R: Value>(self) -> RetainedGroups<'a, E, M, GroupValue<K, R>> {
        self.groups(
            (),
            |q, ()| {
                let admitted = q.numeric_plan::<R>(Some(K::definition()), Operation::Sum)?;
                q.retained_groups(admitted.plan, admitted.reducer, None, None)
            },
            decode_group_value,
        )
    }

    /// Select the retained equivalent of [`Query::group_avg`].
    pub fn group_avg<K: Value, R: Value>(self) -> RetainedGroups<'a, E, M, GroupValue<K, R>> {
        self.groups(
            (),
            |q, ()| {
                let admitted = q.numeric_plan::<R>(Some(K::definition()), Operation::Average)?;
                q.retained_groups(admitted.plan, admitted.reducer, None, None)
            },
            decode_group_value,
        )
    }
}

impl<E: Entity, M: Memory> RetainedCount<'_, E, M> {
    /// Create a job at the current entity revision, with a fixed expiry.
    /// # Errors
    /// Refuses invalid selection, expiry or exhausted job capacity.
    pub fn start(
        self,
        jobs: &mut AggregateJobs<M>,
        now: Timestamp,
        expires: Timestamp,
    ) -> Result<JobHandle, Error> {
        observe!(start, {
            self.query.start_count_job(jobs, now, expires, self.input)
        })
    }

    /// Advance or read saved progress. Supply zero first, then the returned sequence.
    /// # Errors
    /// Refuses mismatched jobs, invalid progress and resource exhaustion.
    pub fn resume(
        self,
        jobs: &mut AggregateJobs<M>,
        handle: &JobHandle,
        sequence: u64,
        now: Timestamp,
    ) -> Result<JobStep<u64>, Error> {
        observe!(resume, {
            let point = ResumePoint { sequence, now };
            self.query.resume_count_job(jobs, handle, point, self.input)
        })
    }
}
impl<E: Entity, M: Memory, R: Value> RetainedValue<'_, E, M, R> {
    /// Create a job at the current entity revision, with a fixed expiry.
    /// # Errors
    /// Refuses invalid selection, expiry or exhausted job capacity.
    pub fn start(
        self,
        jobs: &mut AggregateJobs<M>,
        now: Timestamp,
        expires: Timestamp,
    ) -> Result<JobHandle, Error> {
        observe!(start, {
            let plan = (self.plan)(&self.query)?;
            self.query.start_value(jobs, now, expires, plan)
        })
    }

    /// Advance or read saved progress. Supply zero first, then the returned sequence.
    /// # Errors
    /// Refuses mismatched jobs, invalid progress and resource exhaustion.
    pub fn resume(
        self,
        jobs: &mut AggregateJobs<M>,
        handle: &JobHandle,
        sequence: u64,
        now: Timestamp,
    ) -> Result<JobStep<Option<R>>, Error> {
        observe!(resume, {
            let point = ResumePoint { sequence, now };
            let plan = (self.plan)(&self.query)?;
            self.query.resume_value(jobs, handle, point, plan)
        })
    }
}
impl<'a, E: Entity, M: Memory, T, I> RetainedGroups<'a, E, M, T, I> {
    /// Set the maximum completed results per response (1–32). Supply the returned cursor for the next page.
    /// Page size may change across resumes. A cursor requires a completed job.
    pub fn page(mut self, size: usize, after: Option<&'a GroupCursor>) -> Self {
        self.page = Some(PageRequest { size, after });
        self
    }
    /// Create a job at the current entity revision, with a fixed expiry.
    /// # Errors
    /// Refuses invalid selection, expiry or exhausted job capacity.
    pub fn start(
        self,
        jobs: &mut AggregateJobs<M>,
        now: Timestamp,
        expires: Timestamp,
    ) -> Result<JobHandle, Error> {
        observe!(start, {
            if self.page.is_some() {
                return Err(Error::InvalidQuery);
            }
            let job = (self.plan)(&self.query, self.input)?;
            self.query.start_group_job(jobs, now, expires, job)
        })
    }

    /// Advance or read saved progress. Supply zero first, then the returned sequence.
    /// # Errors
    /// Refuses mismatched jobs, invalid progress and resource exhaustion.
    pub fn resume(
        self,
        jobs: &mut AggregateJobs<M>,
        handle: &JobHandle,
        sequence: u64,
        now: Timestamp,
    ) -> Result<JobStep<GroupPage<T>>, Error> {
        observe!(resume, {
            if self
                .page
                .is_some_and(|page| !(1..=super::super::MAX_GROUPS).contains(&page.size))
            {
                return Err(Error::Limit);
            }
            let point = ResumePoint { sequence, now };
            let job = (self.plan)(&self.query, self.input)?;
            self.query
                .resume_groups(jobs, handle, point, job, self.page, self.decode)
        })
    }
}
