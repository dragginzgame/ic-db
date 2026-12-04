//! Retained grouped aggregates with bounded complete finalization.

use super::{
    super::super::Plan,
    super::{Accumulator, Completed, GroupOrder, Groups, Query, Reducer, ReductionPlan},
    AggregateJobs, CountInput, GroupPage, JobHandle, JobStep, ResumePoint, field_binding, pages,
    prepare, start,
};
use crate::store::read_revision;
use crate::{Entity, Error, Timestamp, Value};
use ic_storage::Memory;
use sha2::{Digest, Sha256};

pub(super) struct GroupJob<'a> {
    plan: Plan<'a>,
    groups: Groups,
    binding: [u8; 32],
}

impl<'a, E: Entity, M: Memory> Query<'a, E, M> {
    pub(super) fn group_count_job<K: Value>(
        &self,
        input: CountInput<'_>,
    ) -> Result<GroupJob<'a>, Error> {
        let ReductionPlan { plan, reducer } = self.group_count_plan::<K>(input)?;
        self.retained_groups(plan, reducer, None, input.field())
    }

    pub(super) fn summary_job<K: Value, S: Value, A: Value>(&self) -> Result<GroupJob<'a>, Error> {
        let summary = self.summary_plan::<K, S, A>()?;
        self.retained_groups(
            summary.plan,
            summary.reducer,
            Some(summary.sum_output),
            None,
        )
    }

    pub(super) fn start_group_job(
        &self,
        jobs: &mut AggregateJobs<M>,
        now: Timestamp,
        expires: Timestamp,
        mut job: GroupJob<'_>,
    ) -> Result<JobHandle, Error> {
        start(
            jobs,
            job.binding,
            read_revision(&self.db.read()?.map, E::SCHEMA)?,
            now,
            expires,
            &Accumulator::Groups(&mut job.groups),
        )
    }

    pub(super) fn resume_groups<T>(
        self,
        jobs: &mut AggregateJobs<M>,
        handle: &JobHandle,
        point: ResumePoint,
        job: GroupJob<'_>,
        page: Option<pages::PageRequest<'_>>,
        decode: fn(&[u8], Completed) -> Result<T, Error>,
    ) -> Result<JobStep<GroupPage<T>>, Error> {
        let GroupJob {
            plan,
            mut groups,
            binding,
        } = job;
        let mut record = jobs.load(handle)?;
        let page = page.or_else(|| {
            matches!(groups.initial, Reducer::Keys(_)).then_some(pages::PageRequest {
                size: super::super::MAX_GROUPS,
                after: None,
            })
        });
        pages::admit(page, handle, &record)?;
        let (rows, bytes) = (self.request.rows, self.request.bytes);
        let changed = prepare(
            &self.db.read()?.map,
            E::SCHEMA,
            self.request,
            &plan,
            Accumulator::Groups(&mut groups),
            &mut record,
            binding,
            point,
        )?;

        record.finish_and_save(jobs, handle, changed, bytes, || {
            pages::group_page(groups, rows, bytes, page, handle, decode)
        })
    }

    pub(super) fn retained_group_value<'p>(
        &self,
        ReductionPlan { plan, reducer }: ReductionPlan<'p>,
    ) -> Result<GroupJob<'p>, Error> {
        self.retained_groups(plan, reducer, None, None)
    }

    pub(super) fn retained_groups<'p>(
        &self,
        plan: Plan<'p>,
        reducer: Reducer,
        summary_sum: Option<crate::ValueSchema>,
        count_field: Option<&str>,
    ) -> Result<GroupJob<'p>, Error> {
        let groups = self
            .request
            .admit_groups(E::SCHEMA, &plan, reducer, summary_sum)?;
        let binding = group_binding(&plan, &groups, self.request.rows, count_field)?;

        Ok(GroupJob {
            plan,
            groups,
            binding,
        })
    }
}

fn group_binding(
    plan: &Plan<'_>,
    groups: &Groups,
    rows: usize,
    count_field: Option<&str>,
) -> Result<[u8; 32], Error> {
    let mut hash = Sha256::new();
    match &groups.initial {
        Reducer::Keys(_) => {
            hash.update(b"ic-db:distinct-keys-job:v1\0");
            hash.update(plan.binding);
            if groups.selection.order == GroupOrder::KeyDescending {
                hash.update(b"key-descending\0");
            } else if groups.selection.order == GroupOrder::FirstOccurrence {
                hash.update(b"first-occurrence:v1\0");
            }

            return Ok(hash.finalize().into());
        }
        Reducer::Numeric(_) => {
            hash.update(b"ic-db:group-numeric-job:v1\0");
            hash.update(super::binding(plan, &groups.initial)?);
        }
        Reducer::Extremum { .. } => {
            hash.update(b"ic-db:group-extremum-job:v1\0");
            hash.update(super::binding(plan, &groups.initial)?);
        }
        Reducer::Distinct { mask, .. } => {
            hash.update(b"ic-db:group-distinct-count-job:v1\0");
            hash.update(mask.to_le_bytes());
        }
        Reducer::Count { .. } => hash.update(b"ic-db:group-count-job:v1\0"),
    }
    hash.update(plan.binding);
    hash.update([
        rows as u8,
        match groups.selection.order {
            GroupOrder::Key => 0,
            GroupOrder::AggregateAscending => 1,
            GroupOrder::AggregateDescending => 2,
            GroupOrder::KeyDescending => 3,
            GroupOrder::Summary(measure, direction) => {
                4 + 2 * measure as u8 + u8::from(direction == crate::SortDirection::Descending)
            }
            GroupOrder::FirstOccurrence => return Err(Error::InvalidQuery),
        },
    ]);
    hash.update([groups.selection.predicates.len() as u8]);
    for term in &groups.selection.predicates {
        if let Some(measure) = term.measure {
            hash.update([measure as u8]);
        }
        hash.update([term.comparison as u8]);
        // Frame admitted operands so binding never relies on implicit widths.
        let bytes = term.operand.as_deref().unwrap_or_default();
        hash.update((bytes.len() as u32).to_le_bytes());
        hash.update(bytes);
    }
    // Preserve conjunction-only bindings; add identity only for actual OR clauses.
    let clauses = super::super::super::or_clause_mask(
        groups.selection.predicates.iter().map(|term| term.or_next),
    );
    if clauses != 0 {
        hash.update(b"group-or-clauses\0");
        hash.update([clauses]);
    }

    let binding = hash.finalize().into();
    Ok(if let Some(sum) = groups.summary_sum {
        let mut encoded = Vec::new();
        crate::schema::encode_type(&mut encoded, sum.value, sum.optional, false)?;
        let mut hash = Sha256::new();
        hash.update(b"ic-db:group-summary:v1\0");
        hash.update(binding);
        hash.update(encoded);
        hash.finalize().into()
    } else {
        field_binding(binding, count_field)
    })
}
