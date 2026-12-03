//! Bounded aggregates over the shared scanner and exact reducers, without row history.

mod float_sum;
pub(super) mod jobs;
mod numeric;

use super::distinct::DistinctKeys;
use super::probe::{MemberProbe, probe_members};
use super::{
    Comparison, MAX_COMPARISON_KEY, MAX_DISTINCT_VALUES, MAX_STATE_BYTES, Plan, PlanOutput, Query,
    QueryPage, admit_ordered_fields, admit_output, admit_projection, comparison_key,
    copy_projection, decode_record, execute, projection_size,
};
use crate::codec::FieldSpan;
use crate::{
    Entity, EntitySchema, Error, FieldType, IndexValue, TypeSchema, Value, ValueSchema, key,
};
use ic_storage::Memory;
use std::{collections::BTreeMap, ops::ControlFlow};

struct ReductionPlan<'a> {
    plan: Plan<'a>,
    reducer: Reducer,
}

struct SummaryPlan<'a> {
    plan: Plan<'a>,
    reducer: Reducer,
    sum_output: ValueSchema,
}

const MAX_GROUPS: usize = 32;

#[derive(Clone, Copy)]
enum CountInput<'a> {
    Rows,
    Field(&'a str),
    Distinct(&'static TypeSchema),
}

impl<'a> CountInput<'a> {
    fn field(self) -> Option<&'a str> {
        if let Self::Field(field) = self {
            Some(field)
        } else {
            None
        }
    }

    fn projection(self) -> Option<&'static TypeSchema> {
        match self {
            Self::Distinct(projection) => Some(projection),
            _ => None,
        }
    }
}

/// A bounded count of matches in one live traversal page.
#[derive(Debug)]
pub struct CountPage {
    /// Matches in this page.
    pub count: u64,
    /// Resume even when this page counted zero matches.
    pub next: Option<super::QueryCursor>,
    /// Physical candidates consumed by this page.
    pub examined: usize,
    /// Owner rows read for residual predicates.
    pub fetched: usize,
}

/// Numeric result used to order completed summary groups.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum SummaryMeasure {
    /// Number of present operands.
    Count = 0,
    /// Completed sum.
    Sum = 1,
    /// Average after rounding to the declared result type.
    Average = 2,
}

/// Completed-group ordering. Aggregate ties always use ascending canonical keys.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GroupOrder {
    /// Ascending group-key tuple, in canonical field-name order (the default).
    #[default]
    Key,
    /// Ascending aggregate value; absent values precede present values.
    AggregateAscending,
    /// Descending aggregate value; absent values follow present values.
    AggregateDescending,
    /// Descending group-key tuple, in canonical field-name order; absence sorts last.
    KeyDescending,
    /// Retained DISTINCT keys in first matching input order.
    FirstOccurrence,
    /// Order a grouped numeric summary by one completed measure.
    Summary(SummaryMeasure, super::SortDirection),
}

struct GroupPredicate<T> {
    measure: Option<SummaryMeasure>,
    comparison: Comparison,
    operand: T,
    or_next: bool,
}

#[derive(Default)]
pub(super) struct GroupRequest<'a> {
    predicates: Vec<GroupPredicate<IndexValue<'a>>>,
    order: Option<GroupOrder>,
    page: Option<jobs::pages::PageRequest<'a>>,
}
impl GroupRequest<'_> {
    fn admit_start_page(&self) -> Result<(), Error> {
        if self.page.is_some() {
            return Err(Error::InvalidQuery);
        }
        Ok(())
    }

    pub(super) fn is_empty(&self) -> bool {
        self.predicates.is_empty() && self.order.is_none() && self.page.is_none()
    }

    fn admit(
        &self,
        entity: &EntitySchema,
        reducer: &Reducer,
        summary_sum: Option<ValueSchema>,
    ) -> Result<Selection, Error> {
        if self
            .page
            .is_some_and(|page| !(1..=MAX_GROUPS).contains(&page.size))
        {
            return Err(Error::Limit);
        }
        let field = match reducer {
            Reducer::Keys(_) => {
                let order = self.order.unwrap_or_default();
                if !self.predicates.is_empty()
                    || !matches!(
                        order,
                        GroupOrder::Key | GroupOrder::KeyDescending | GroupOrder::FirstOccurrence
                    )
                {
                    return Err(Error::InvalidQuery);
                }

                return Ok(Selection {
                    predicates: Vec::new(),
                    order,
                    optional: false,
                });
            }
            Reducer::Count { .. } | Reducer::Distinct { .. } => ValueSchema {
                value: FieldType::Nat64,
                optional: false,
            },
            Reducer::Extremum { position, .. } => {
                let field = &entity.fields[*position];

                ValueSchema {
                    value: field.value,
                    optional: field.optional,
                }
            }
            Reducer::Numeric(state) => state.output(),
        };
        if self.order == Some(GroupOrder::FirstOccurrence) {
            return Err(Error::InvalidQuery);
        }
        // Extrema/numeric results may be absent even with required input fields.
        let absent_result = !matches!(reducer, Reducer::Count { .. } | Reducer::Distinct { .. });
        let predicates = self
            .predicates
            .iter()
            .map(
                |&GroupPredicate {
                     comparison,
                     operand: value,
                     or_next,
                     measure,
                 }| {
                    let (field, absent_result) = match (measure, summary_sum) {
                        (None, None) => (field, absent_result),
                        (Some(SummaryMeasure::Count), Some(_)) => (
                            ValueSchema {
                                value: FieldType::Nat64,
                                optional: false,
                            },
                            false,
                        ),
                        (Some(SummaryMeasure::Sum), Some(sum)) => (sum, true),
                        (Some(SummaryMeasure::Average), Some(_)) => (field, true),
                        _ => return Err(Error::InvalidQuery),
                    };
                    super::admit_literal_size(&value)?;
                    comparison.admit(field.value, absent_result, value)?;
                    let key = if value == IndexValue::Absent {
                        None
                    } else {
                        let key = value.component(field.optional);
                        if key.len() > MAX_COMPARISON_KEY {
                            return Err(Error::Limit);
                        }

                        Some(key)
                    };

                    Ok(GroupPredicate {
                        measure,
                        comparison,
                        operand: key,
                        or_next,
                    })
                },
            )
            .collect::<Result<_, Error>>()?;

        Ok(Selection {
            predicates,
            order: self.order.unwrap_or_default(),
            optional: field.optional,
        })
    }
}

struct Selection {
    predicates: Vec<GroupPredicate<Option<Vec<u8>>>>,
    order: GroupOrder,
    // Physical comparison-key framing, distinct from an absent aggregate result.
    optional: bool,
}

impl Selection {
    fn needs_summary_key(&self, measure: SummaryMeasure) -> bool {
        matches!(self.order, GroupOrder::Summary(ordered, _) if ordered == measure)
            || self
                .predicates
                .iter()
                .any(|term| term.measure == Some(measure))
    }

    fn accepts<'a>(&self, key: impl Fn(Option<SummaryMeasure>) -> Option<&'a [u8]>) -> bool {
        self.predicates
            .split_inclusive(|term| !term.or_next)
            .all(|clause| {
                clause.iter().any(|term| {
                    term.comparison.accepts(
                        key(term.measure),
                        term.operand.as_deref(),
                        self.optional && term.measure != Some(SummaryMeasure::Count),
                    )
                })
            })
    }
}

/// A completed aggregate and its execution costs. No partial result or cursor.
#[derive(Debug)]
pub struct Aggregate<T> {
    /// Completed value over all matching input rows.
    pub value: T,
    /// Examined primary/index candidates, including residual nonmatches and missing point probes.
    pub examined: usize,
    /// Fetched and validated source rows.
    pub fetched: usize,
    /// Encoded result bytes, excluding transport framing.
    pub output_bytes: usize,
}

impl Aggregate<u64> {
    fn at_least(self, minimum: u64) -> Aggregate<bool> {
        Aggregate {
            value: self.value >= minimum,
            examined: self.examined,
            fetched: self.fetched,
            output_bytes: 1,
        }
    }
}

/// One complete group. Absent optional key values belong to a group too.
#[derive(Debug)]
pub struct GroupCount<K> {
    /// Projected grouping tuple in an ordinary named record.
    pub key: K,
    /// Matching rows, or present operand values for `group_count_field`.
    pub count: u64,
}

/// Completed numeric summaries and the work of their shared scan.
pub type GroupSummaries<K, S, A> = Aggregate<Vec<GroupSummary<K, S, A>>>;

/// A page of completed retained numeric summaries.
pub type GroupSummaryPage<K, S, A> = jobs::GroupPage<GroupSummary<K, S, A>>;

/// Count, sum and average of one numeric operand in a completed group.
#[derive(Debug)]
pub struct GroupSummary<K, S, A> {
    /// Grouping record.
    pub key: K,
    /// Number of present operands (the average denominator).
    pub count: u64,
    /// Exact sum converted to the declared sum result.
    pub sum: Option<S>,
    /// Average rounded once to the declared average result.
    pub average: Option<A>,
}

/// One complete group's aggregate value, preserving all-absent groups.
#[derive(Debug)]
pub struct GroupValue<K, R> {
    /// Projected grouping tuple, including optional absent keys.
    pub key: K,
    /// Single-field result record, or `None` when the group has no present operand.
    pub value: Option<R>,
}

impl<'a, E: Entity, M: Memory> Query<'a, E, M> {
    /// Page completed retained groups, returning at most 1..=32 rows per response.
    /// `limit` still caps the complete selected result and binds the job. Page size
    /// and byte allowance may change. Supply None for the first page; continuation
    /// is valid only for a completed job. Only grouped resume terminals accept this.
    #[must_use]
    pub fn group_page(mut self, size: usize, after: Option<&'a jobs::GroupCursor>) -> Self {
        self.request.groups.page = Some(jobs::pages::PageRequest { size, after });

        self
    }

    /// Add an AND predicate on the completed aggregate value, before group ordering
    /// and output limits. At most eight terms. Counts require Nat64 operands;
    /// extrema require the source type; sums require the declared result type.
    /// Absent values support Eq/Ne only. Text and Blob extrema also accept StartsWith,
    /// EndsWith and Contains.
    /// Only grouped terminals accept this modifier, even for empty input.
    #[must_use]
    pub fn filter_groups(self, comparison: Comparison, value: impl Into<IndexValue<'a>>) -> Self {
        self.add_group_clause(std::iter::once((None, comparison, value.into())))
    }

    /// Require a completed summary measure to satisfy the comparison before ordering or limiting.
    /// Calls are ANDed. Count uses Nat64; sum and average use their declared result types.
    #[must_use]
    pub fn filter_summary(
        self,
        measure: SummaryMeasure,
        comparison: Comparison,
        value: impl Into<IndexValue<'a>>,
    ) -> Self {
        self.add_group_clause(std::iter::once((Some(measure), comparison, value.into())))
    }

    /// Require at least one comparison on a completed count, sum or rounded average.
    /// Alternatives can name different measures. Separate clauses are ANDed.
    /// A clause must be nonempty and all group predicates share the eight-term limit.
    #[must_use]
    pub fn filter_summary_any(
        self,
        alternatives: &[(SummaryMeasure, Comparison, IndexValue<'a>)],
    ) -> Self {
        self.add_group_clause(
            alternatives
                .iter()
                .map(|&(measure, comparison, value)| (Some(measure), comparison, value)),
        )
    }

    /// Add an OR clause on completed aggregate values, ANDed with other group
    /// filters. The clause must be nonempty; all group filters together permit
    /// eight comparisons. Every operand is admitted before reading any rows.
    /// Uses `filter_groups`' exact type and absence rules. All groups must finish
    /// and validate before selection, ordering and output limits. Clause boundaries
    /// bind retained jobs; a singleton clause is equivalent to `filter_groups`.
    #[must_use]
    pub fn filter_groups_any(self, alternatives: &[(Comparison, IndexValue<'a>)]) -> Self {
        self.add_group_clause(
            alternatives
                .iter()
                .map(|&(comparison, value)| (None, comparison, value)),
        )
    }

    fn add_group_clause(
        mut self,
        terms: impl ExactSizeIterator<Item = (Option<SummaryMeasure>, Comparison, IndexValue<'a>)>,
    ) -> Self {
        super::append_clause(
            &mut self.request.groups.predicates,
            &mut self.request.over_limit,
            terms,
            |(measure, comparison, operand), or_next| GroupPredicate {
                measure,
                comparison,
                operand,
                or_next,
            },
        );

        self
    }

    /// Order completed groups before applying output limits. Retained DISTINCT
    /// also accepts key order and first-occurrence order. The last call selects the order.
    #[must_use]
    pub fn order_groups(mut self, order: GroupOrder) -> Self {
        self.request.groups.order = Some(order);

        self
    }

    /// Minimum present value of an exact single-field record projection.
    /// Supports ordered scalars/unit enums without requiring an index. The result
    /// preserves the declared type and optionality; empty/all-absent input returns
    /// `None`. `limit` never truncates input. Only the winning record's bytes count
    /// toward the engine output bound; an absent result occupies zero payload bytes.
    /// # Errors
    /// Refuses multi-field projections, unsupported types, cursors, DISTINCT and
    /// explicit ordering. Work exhaustion or a comparison key beyond 4096 bytes
    /// returns `Limit`; an oversized winning result returns `RowTooLarge`.
    /// Ordinary projection/query errors apply. Completion must precede `work_limit`.
    /// # Panics
    /// Supplier corruption traps without repair.
    pub fn min<R: Value>(self) -> Result<Aggregate<Option<R>>, Error> {
        observe!(query, { self.extremum(Extremum::Min) })
    }

    /// Maximum present value, with the same types, bounds and empty-input behavior
    /// as [`Self::min`]. Equal operands retain the first encountered value.
    /// # Errors
    /// The same projection, resource and query errors as [`Self::min`].
    /// # Panics
    /// Supplier corruption traps without repair.
    pub fn max<R: Value>(self) -> Result<Aggregate<Option<R>>, Error> {
        observe!(query, { self.extremum(Extremum::Max) })
    }

    fn extremum<R: Value>(self, kind: Extremum) -> Result<Aggregate<Option<R>>, Error> {
        let admitted = self.extremum_plan::<R>(kind)?;
        self.extremum_value(admitted, kind, decode_record)
    }

    fn extremum_plan<R: Value>(&self, kind: Extremum) -> Result<ReductionPlan<'a>, Error> {
        let plan = self.aggregate_plan(Some(R::definition()), false)?;
        let reducer = Reducer::extremum(
            E::SCHEMA,
            plan.row_output.mask().ok_or(Error::InvalidQuery)?,
            kind,
        )?;

        Ok(ReductionPlan { plan, reducer })
    }

    pub(super) fn column_extremum<T>(
        self,
        position: u8,
        kind: Extremum,
        decode: impl FnOnce(&[u8]) -> Result<T, Error>,
    ) -> Result<Aggregate<Option<T>>, Error> {
        let mut plan = self.aggregate_plan(None, false)?;
        let mask = 1u32
            .checked_shl(u32::from(position))
            .filter(|_| usize::from(position) < E::SCHEMA.fields.len())
            .ok_or(Error::InvalidQuery)?;
        plan.row_output = super::RowOutput::Projected(mask);
        plan.selected |= mask;
        let reducer = Reducer::extremum(E::SCHEMA, mask, kind)?;
        self.extremum_value(ReductionPlan { plan, reducer }, kind, decode)
    }

    fn extremum_value<T>(
        mut self,
        ReductionPlan {
            mut plan,
            mut reducer,
        }: ReductionPlan<'a>,
        kind: Extremum,
        decode: impl FnOnce(&[u8]) -> Result<T, Error>,
    ) -> Result<Aggregate<Option<T>>, Error> {
        let mask = plan.row_output.mask().ok_or(Error::InvalidQuery)?;
        let field = &E::SCHEMA.fields[mask.trailing_zeros() as usize];
        if super::order::select_extremum_endpoint(E::SCHEMA, &mut self.request, &mut plan, field)? {
            plan.descending = matches!(kind, Extremum::Max);
            self.request.goal = super::RowGoal::First;
        } else {
            super::order::select_unique_aggregate_path(E::SCHEMA, &self.request, &mut plan)?;
        }
        let page = self.scan_aggregate(&plan, Accumulator::Scalar(&mut reducer))?;
        let (value, bytes) = scalar_output_with(reducer, self.request.bytes, decode)?;
        Ok(page.into_aggregate(value, bytes))
    }

    fn scalar_value<R: Value>(
        self,
        ReductionPlan {
            mut plan,
            mut reducer,
        }: ReductionPlan<'_>,
    ) -> Result<Aggregate<Option<R>>, Error> {
        super::order::select_unique_aggregate_path(E::SCHEMA, &self.request, &mut plan)?;
        let page = self.scan_aggregate(&plan, Accumulator::Scalar(&mut reducer))?;
        let (value, output_bytes) = scalar_output(reducer, self.request.bytes)?;

        Ok(page.into_aggregate(value, output_bytes))
    }

    /// Minimum present operand per group. `K` is an exact grouping record; `R`
    /// is an exact single-field operand record. They may overlap. All-absent
    /// groups retain `None`; empty input yields no groups. No index is required.
    /// Groups default to ascending canonical field-name tuple order;
    /// `filter_groups` and `order_groups` select completed results. `limit` selects
    /// completed groups, never input rows. Output bytes are the key record plus
    /// the present winning record; transport option framing is excluded.
    /// At most 32 groups and 128 KiB of retained keys, records and reducer payloads
    /// are admitted. Every comparison key is bounded to 4096 bytes. Winner growth
    /// is charged, and replacement releases the previous winner's charge.
    /// # Errors
    /// The projection, work and shape refusals of [`Self::min`] apply. Group or
    /// retained-state exhaustion returns `Limit`. An oversized output group
    /// returns `RowTooLarge`; combined output exhaustion returns `Limit`.
    /// # Panics
    /// Supplier corruption traps without repair.
    pub fn group_min<K: Value, R: Value>(self) -> Result<Aggregate<Vec<GroupValue<K, R>>>, Error> {
        observe!(query, { self.group_extrema(Extremum::Min) })
    }

    /// Maximum present operand per group, with the contract of [`Self::group_min`].
    /// # Errors
    /// The same projection, work, state, shape and output refusals as grouped minimum.
    /// # Panics
    /// Supplier corruption traps without repair.
    pub fn group_max<K: Value, R: Value>(self) -> Result<Aggregate<Vec<GroupValue<K, R>>>, Error> {
        observe!(query, { self.group_extrema(Extremum::Max) })
    }

    fn group_extrema<K: Value, R: Value>(
        self,
        kind: Extremum,
    ) -> Result<Aggregate<Vec<GroupValue<K, R>>>, Error> {
        let admitted = self.group_extremum_plan::<K, R>(kind)?;
        self.group_values(admitted)
    }

    fn group_extremum_plan<K: Value, R: Value>(
        &self,
        kind: Extremum,
    ) -> Result<ReductionPlan<'a>, Error> {
        let mut plan = self.aggregate_plan(Some(K::definition()), true)?;
        let operand = admit_projection(E::SCHEMA, R::definition())?;
        let initial = Reducer::extremum(E::SCHEMA, operand, kind)?;
        plan.selected |= operand;

        Ok(ReductionPlan {
            plan,
            reducer: initial,
        })
    }

    fn group_values<K: Value, R: Value>(
        self,
        ReductionPlan { mut plan, reducer }: ReductionPlan<'_>,
    ) -> Result<Aggregate<Vec<GroupValue<K, R>>>, Error> {
        super::order::select_unique_aggregate_path(E::SCHEMA, &self.request, &mut plan)?;
        self.grouped(&plan, reducer, None, decode_group_value)
    }

    /// Whether at least one row matches, without materializing an entity.
    /// Can seek a mandatory equality prefix and evaluate remaining filters on its owner rows.
    /// A bounded list of complete keys can be probed in key order. Each hit is validated.
    /// Stops after validating the first matching row; later rows are not inspected.
    /// Returns false only after observing the end of the selected input.
    /// `limit` does not truncate input. The boolean result occupies one byte.
    /// # Errors
    /// Refuses cursors, DISTINCT, explicit ordering and group modifiers, as for
    /// `count`. If no examined row matches and another candidate remains
    /// beyond `work_limit`, returns `Limit`.
    /// Ordinary admission and examined-row integrity errors still apply.
    /// # Panics
    /// Supplier corruption traps without repair, as for ordinary query execution.
    pub fn exists(self) -> Result<Aggregate<bool>, Error> {
        observe!(query, { Ok(self.validated_count_until(1)?.at_least(1)) })
    }

    /// Count all matching rows in one synchronous execution. Empty input yields zero.
    /// Uses maintained cardinality when all rows qualify. Physical index keys can
    /// answer fully covered index ranges or primary-key comparison ranges. A partially covered
    /// equality prefix narrows the owner rows checked by the remaining predicates.
    /// Membership counts can probe distinct complete primary or secondary keys within
    /// the work budget. A hit requires an owner read only when its filters need row values. Use
    /// [`Self::count_validated`] to check each visited row and selected index owner.
    /// `limit` does not limit input; the scalar output occupies eight bytes.
    /// A scan completes when its last candidate uses the final unit of work. Use `start_count`/`resume_count` for retained work.
    /// # Errors
    /// Refuses cursors, DISTINCT, explicit ordering and the ordinary query failures.
    /// Work exhaustion returns `Limit`, never a partial count. Too few output bytes
    /// returns `RowTooLarge`.
    /// # Panics
    /// Supplier corruption traps without repair, as for ordinary query execution.
    pub fn count(self) -> Result<Aggregate<u64>, Error> {
        observe!(query, {
            self.admit_count_output()?;
            self.count_until(u64::MAX)
        })
    }

    /// Count matches in one bounded read-only page. Work limits candidates;
    /// a continuation can accompany a zero count. Each call sees live data.
    /// # Errors
    /// Refuses ordering, DISTINCT, grouping and foreign cursors. The count
    /// needs eight output bytes. The row limit does not truncate aggregate input.
    pub fn count_page(self) -> Result<CountPage, Error> {
        observe!(query, {
            self.admit_count_output()?;
            if self.request.order.is_some() || self.request.descending || self.request.distinct {
                return Err(Error::InvalidQuery);
            }
            let db = self.db.read()?;
            let projection = Some(super::Projection::CountPage);
            let mut plan = Plan::for_database(
                &db,
                E::SCHEMA,
                &self.request,
                projection,
                PlanOutput::ImmediateCount,
            )?;
            super::order::select_filtered_path(
                E::SCHEMA,
                &self.request,
                &plan,
                Some(MemberProbe::CountWithRows),
            )?
            .apply_index(E::SCHEMA, &mut plan);
            plan.bind_cursor(
                E::SCHEMA,
                &self.request,
                db.schema.fingerprint(),
                db.incarnation,
                projection,
            )?;
            let mut remaining = u64::MAX;
            let page = execute(
                &db.map,
                E::SCHEMA,
                &self.request,
                &plan,
                Some(Accumulator::Until(&mut remaining)),
            )?;
            Ok(CountPage {
                count: u64::MAX - remaining,
                next: page.next,
                examined: page.examined,
                fetched: page.fetched,
            })
        })
    }

    /// Test a minimum match count, stopping as soon as the requested number is proven.
    /// Uses the same maintained counts and covered keys as `count`.
    /// Zero is true after admission. The result occupies one byte.
    /// # Errors
    /// Returns ordinary count admission errors and `Limit` if work runs out before
    /// either reaching the threshold or exhausting the input.
    pub fn has_at_least(self, minimum: u64) -> Result<Aggregate<bool>, Error> {
        observe!(query, { Ok(self.count_until(minimum)?.at_least(minimum)) })
    }

    fn admit_count_output(&self) -> Result<(), Error> {
        if self.request.bytes < size_of::<u64>() {
            return Err(Error::RowTooLarge);
        }
        Ok(())
    }

    fn count_until(self, stop: u64) -> Result<Aggregate<u64>, Error> {
        if self.request.is_plain_count() {
            return self.entity_count();
        }
        let mut plan = self.count_plan(None)?;
        if stop == 0 {
            return Ok(Aggregate {
                value: 0,
                examined: 0,
                fetched: 0,
                output_bytes: 8,
            });
        }
        if self.request.index.is_none()
            && plan.admitted_clauses(&self.request).all(|(clause, terms)| {
                clause.iter().zip(terms).any(|(p, term)| {
                    p.constant_comparison(E::SCHEMA) == Some(true)
                        || (term.tests_presence && E::SCHEMA.field_is_required(p.field))
                })
            })
        {
            return self.entity_count();
        }
        if let Some(count) = probe_members(
            &self.db,
            E::SCHEMA,
            &self.request,
            &plan,
            MemberProbe::CountKeys,
            stop,
        )? {
            return Ok(count);
        }
        let path = super::order::select_filtered_path(
            E::SCHEMA,
            &self.request,
            &plan,
            Some(MemberProbe::CountWithRows),
        )?;
        let covered = path.keys_cover_predicates;
        path.apply_index(E::SCHEMA, &mut plan);
        if covered {
            return self.count_keys(&plan, stop);
        }
        self.count_matching_rows(&plan, MemberProbe::CountWithRows, stop)
    }

    fn validated_count_until(&self, stop: u64) -> Result<Aggregate<u64>, Error> {
        let mut plan = self.count_plan(None)?;
        self.select_aggregate_row_path(&mut plan, Some(MemberProbe::ValidateRows))?;

        self.count_matching_rows(&plan, MemberProbe::ValidateRows, stop)
    }

    fn count_matching_rows(
        &self,
        plan: &Plan<'_>,
        probe: MemberProbe,
        stop: u64,
    ) -> Result<Aggregate<u64>, Error> {
        if let Some(count) = probe_members(&self.db, E::SCHEMA, &self.request, plan, probe, stop)? {
            return Ok(count);
        }
        let mut remaining = stop;
        let page = self.scan_aggregate(plan, Accumulator::Until(&mut remaining))?;
        Ok(page.into_aggregate(stop - remaining, 8))
    }

    fn entity_count(&self) -> Result<Aggregate<u64>, Error> {
        Ok(Aggregate {
            value: self.db.read()?.cardinality::<E>()?,
            examined: 0,
            fetched: 0,
            output_bytes: 8,
        })
    }

    /// Count by validating each visited row, including its selected index entry.
    /// For bounded exact-key lists, each distinct candidate costs one probe,
    /// including misses. Every hit is checked before returning the count.
    /// # Errors
    /// Returns the same admission and resource errors as [`Self::count`], and
    /// reports corruption encountered during traversal.
    pub fn count_validated(self) -> Result<Aggregate<u64>, Error> {
        observe!(query, {
            self.admit_count_output()?;
            self.validated_count_until(u64::MAX)
        })
    }

    /// Count physical entries in the range selected by `using_index` and its
    /// leading operands. This reads neither index values nor owner rows. A
    /// dangling index entry counts as one. Use [`Self::count_validated`] to validate rows.
    /// Like other scalar counts, the row limit does not truncate the input.
    /// # Errors
    /// Requires an explicit index. Row predicates, ordering, cursors, grouping
    /// and DISTINCT refuse. A range with more entries than the work limit returns
    /// `Limit`; fewer than eight output bytes returns `RowTooLarge`.
    /// # Panics
    /// Malformed supplier storage can trap during traversal.
    pub fn count_index_entries(self) -> Result<Aggregate<u64>, Error> {
        observe!(query, {
            if self.request.index.is_none() || !self.request.predicates.is_empty() {
                return Err(Error::InvalidQuery);
            }
            self.admit_count_output()?;
            let plan = self.count_plan(None)?;

            self.count_keys(&plan, u64::MAX)
        })
    }

    fn count_keys(&self, plan: &Plan<'_>, stop: u64) -> Result<Aggregate<u64>, Error> {
        let bounds = super::range::bounds(E::SCHEMA, &self.request, plan)?;
        let mut examined = 0;
        if let Some(range) = bounds {
            let db = self.db.read()?;
            if let Some(key) = super::range::exact_key(&range) {
                examined = usize::from(db.map.contains_key(key));
            } else {
                let keys = db.map.keys_range((range.0.as_ref(), range.1.as_ref()));
                for _ in keys {
                    if examined == self.request.work {
                        return Err(Error::Limit);
                    }
                    examined += 1;
                    if examined as u64 == stop {
                        break;
                    }
                }
            }
        }

        Ok(Aggregate {
            value: examined as u64,
            examined,
            fetched: 0,
            output_bytes: 8,
        })
    }

    /// Count present values of a top-level field, including non-scalar fields.
    /// Empty input and all-absent input yield zero; present empty values count.
    /// Limits, refusals and corruption traps are the same as [`Self::count`].
    /// # Errors
    /// Unknown fields refuse even for empty input. Ordinary count errors apply.
    /// # Panics
    /// Supplier corruption traps without repair.
    pub fn count_field(self, field: &str) -> Result<Aggregate<u64>, Error> {
        observe!(query, {
            self.admit_count_output()?;
            let mut plan = self.count_plan(None)?;
            self.select_aggregate_row_path(&mut plan, None)?;
            let reducer = self.count_reducer(Some(field))?;

            self.scalar_count_value(&plan, reducer)
        })
    }

    /// Count distinct projected tuples, including absent values. An indexed filter can narrow the input.
    /// Retain at most 32 distinct comparison keys, each at most 4096 bytes, within
    /// the shared 128-KiB state bound. No projected records are retained. `limit`
    /// never truncates this count. The scalar result occupies eight bytes.
    /// A mandatory literal equality or fixed index prefix excludes that field
    /// from the comparison key. An empty input still counts zero tuples.
    /// # Errors
    /// Ordinary count/projection errors and distinct-state exhaustion refuse.
    /// # Panics
    /// Supplier corruption traps without repair.
    pub fn count_distinct<K: Value>(self) -> Result<Aggregate<u64>, Error> {
        observe!(query, {
            self.admit_count_output()?;
            let mut plan = self.count_plan(Some(K::definition()))?;
            self.select_aggregate_row_path(&mut plan, None)?;
            let projected = plan.row_output.mask().ok_or(Error::InvalidQuery)?;
            let fixed = super::fixed::fixed_fields(E::SCHEMA, &self.request, &plan);

            self.scalar_count_value(&plan, Reducer::distinct(projected & !fixed))
        })
    }

    fn select_aggregate_row_path(
        &self,
        plan: &mut Plan<'a>,
        probe: Option<MemberProbe>,
    ) -> Result<(), Error> {
        if plan.index.is_none() {
            super::order::select_filtered_path(E::SCHEMA, &self.request, plan, probe)?
                .apply_index(E::SCHEMA, plan);
        }

        Ok(())
    }

    fn scalar_count_value(
        self,
        plan: &Plan<'_>,
        mut reducer: Reducer,
    ) -> Result<Aggregate<u64>, Error> {
        let page = self.scan_aggregate(plan, Accumulator::Scalar(&mut reducer))?;

        Ok(page.into_aggregate(reducer.finish(false)?.into_count()?, 8))
    }

    /// Count matching rows grouped by an exact named-record projection.
    /// Keys support ordered scalars/unit enums, including optional absence; no index
    /// is required. Results default to ascending tuple order in canonical field-name order.
    /// `filter_groups` and `order_groups` select completed results before output limits.
    /// `limit` selects the first completed groups (1..=32), never input rows.
    /// The engine output allowance bounds key-record bytes plus eight count bytes per group.
    /// Empty input yields no groups. At most 32 groups and 128 KiB of key/output
    /// state may be retained, independently of the requested output limit;
    /// each comparison key is capped at 4096 bytes, independently of index-key limits.
    /// # Errors
    /// Refuses unsupported key types, cursors, DISTINCT and explicit ordering.
    /// Work, group or retained-state exhaustion returns `Limit`, never partial groups.
    /// Completion must be established within `work_limit`; a boundary scan can refuse.
    /// Ordinary projection/query integrity and byte-limit errors also apply.
    /// # Panics
    /// Supplier corruption traps without repair, as for ordinary query execution.
    pub fn group_count<K: Value>(self) -> Result<Aggregate<Vec<GroupCount<K>>>, Error> {
        observe!(query, { self.group_counts(CountInput::Rows) })
    }

    /// Count present operand values within each projected group. Groups whose
    /// operands are all absent remain in the output with count zero. The operand
    /// may be any top-level stored field and need not belong to the group key.
    /// Bounds and ordering are the same as [`Self::group_count`].
    /// # Errors
    /// Unknown operands and ordinary grouped-count errors refuse.
    /// # Panics
    /// Supplier corruption traps without repair.
    pub fn group_count_field<K: Value>(
        self,
        field: &str,
    ) -> Result<Aggregate<Vec<GroupCount<K>>>, Error> {
        observe!(query, { self.group_counts(CountInput::Field(field)) })
    }

    /// Count distinct projected `R` tuples within each projected `K` group.
    /// Absence is a tuple component, as for [`Self::count_distinct`]; an all-absent
    /// group has one distinct tuple, not zero. Projections may overlap. No index
    /// is required. Complete input before group filtering/order and output limits.
    /// Each group's set compares only operand fields that can vary within it.
    /// Retain at most 32 groups and 32 distinct tuples per group, with one shared
    /// 128-KiB state allowance and a 4096-byte cap per comparison key.
    /// # Errors
    /// Refuses unsupported projections, cursors, DISTINCT and explicit input order.
    /// Work, cardinality or byte exhaustion returns `Limit`, never partial counts.
    /// Ordinary grouped-count output and integrity errors apply.
    /// # Panics
    /// Supplier corruption traps without repair.
    pub fn group_count_distinct<K: Value, R: Value>(
        self,
    ) -> Result<Aggregate<Vec<GroupCount<K>>>, Error> {
        observe!(query, {
            self.group_counts(CountInput::Distinct(R::definition()))
        })
    }

    fn group_count_plan<K: Value>(
        &self,
        input: CountInput<'_>,
    ) -> Result<ReductionPlan<'a>, Error> {
        let mut plan = self.aggregate_plan(Some(K::definition()), true)?;
        let reducer = if let CountInput::Distinct(record) = input {
            let operand = admit_projection(E::SCHEMA, record)?;
            admit_ordered_fields(E::SCHEMA, operand)?;
            plan.selected |= operand;
            Reducer::distinct(operand)
        } else {
            self.count_reducer(input.field())?
        };
        Ok(ReductionPlan { plan, reducer })
    }

    fn group_counts<K: Value>(
        self,
        input: CountInput<'_>,
    ) -> Result<Aggregate<Vec<GroupCount<K>>>, Error> {
        let ReductionPlan {
            mut plan,
            mut reducer,
        } = self.group_count_plan::<K>(input)?;
        self.select_aggregate_row_path(&mut plan, None)?;
        if let Reducer::Distinct { mask, .. } = &mut reducer {
            let grouped = plan.row_output.mask().ok_or(Error::InvalidQuery)?;
            let fixed = super::fixed::fixed_fields(E::SCHEMA, &self.request, &plan);
            *mask &= !(grouped | fixed);
        }
        self.grouped(&plan, reducer, None, decode_group_count)
    }

    fn count_reducer(&self, field: Option<&str>) -> Result<Reducer, Error> {
        // Presence needs only the validated tag, not an ordered scalar slot.
        let presence = field
            .map(|name| E::SCHEMA.field_position(name).ok_or(Error::InvalidQuery))
            .transpose()?
            .filter(|&i| E::SCHEMA.fields[i].optional);

        Ok(Reducer::Count { presence, total: 0 })
    }

    fn scan_aggregate(
        &self,
        plan: &Plan<'_>,
        accumulator: Accumulator<'_>,
    ) -> Result<QueryPage<Vec<u8>>, Error> {
        execute(
            &self.db.read()?.map,
            E::SCHEMA,
            &self.request,
            plan,
            Some(accumulator),
        )
    }

    fn grouped<T>(
        &self,
        plan: &Plan<'_>,
        initial: Reducer,
        summary_sum: Option<ValueSchema>,
        decode: fn(&[u8], Completed) -> Result<T, Error>,
    ) -> Result<Aggregate<Vec<T>>, Error> {
        self.request.groups.admit_start_page()?;
        let mut groups = self
            .request
            .admit_groups(E::SCHEMA, plan, initial, summary_sum)?;
        let page = self.scan_aggregate(plan, Accumulator::Groups(&mut groups))?;

        let mut output_bytes = 0;
        let value = groups
            .into_output(self.request.rows)?
            .into_iter()
            .map(|(key, result)| {
                admit_output(
                    key.len() + result.encoded_len(),
                    self.request.bytes,
                    &mut output_bytes,
                )?;

                decode(&key, result)
            })
            .collect::<Result<_, Error>>()?;

        Ok(page.into_aggregate(value, output_bytes))
    }

    fn count_plan(&self, output: Option<&TypeSchema>) -> Result<Plan<'a>, Error> {
        self.request
            .aggregate_plan(&self.db, E::SCHEMA, output, PlanOutput::ImmediateCount)
    }

    fn aggregate_plan(
        &self,
        output: Option<&TypeSchema>,
        group_output: bool,
    ) -> Result<Plan<'a>, Error> {
        self.request.aggregate_plan(
            &self.db,
            E::SCHEMA,
            output,
            PlanOutput::Aggregate {
                grouped: group_output,
            },
        )
    }
}

impl<'a> super::Request<'a> {
    // Only a plain, bounded request can use entity metadata before planning.
    // Match every request field so new builder options require an explicit decision.
    fn is_plain_count(&self) -> bool {
        matches!(self, Self {
            predicates,
            groups,
            index: None,
            order: None,
            descending: false,
            distinct: false,
            cursor: None,
            goal: super::RowGoal::Page,
            rows: _, work: _, bytes: _, over_limit: _,
        } if predicates.is_empty() && groups.is_empty() && self.within_limits())
    }

    fn admit_groups(
        &self,
        entity: &EntitySchema,
        plan: &Plan<'_>,
        initial: Reducer,
        summary_sum: Option<ValueSchema>,
    ) -> Result<Groups, Error> {
        if summary_sum.is_none() && matches!(self.groups.order, Some(GroupOrder::Summary(..))) {
            return Err(Error::InvalidQuery);
        }
        Ok(Groups {
            selection: self.groups.admit(entity, &initial, summary_sum)?,
            summary_sum,
            mask: plan.row_output.mask().ok_or(Error::InvalidQuery)?,
            initial,
            rows: BTreeMap::new(),
            state_bytes: 0,
        })
    }

    fn aggregate_plan<M: Memory>(
        &self,
        source: &super::QuerySource<'_, M>,
        entity: &'static EntitySchema,
        output: Option<&TypeSchema>,
        kind: PlanOutput,
    ) -> Result<Plan<'a>, Error> {
        if self.cursor.is_some()
            || self.distinct
            || ((self.order.is_some() || self.descending)
                && self.groups.order != Some(GroupOrder::FirstOccurrence))
        {
            return Err(Error::InvalidQuery);
        }
        let db = source.read()?;
        let mut plan = Plan::for_database(
            &db,
            entity,
            self,
            output.map(super::Projection::Record),
            kind,
        )?;
        if let Some(mask) = plan.row_output.mask() {
            admit_ordered_fields(entity, mask)?;
            plan.selected |= mask;
        }

        Ok(plan)
    }
}

fn scalar_output<R: Value>(reducer: Reducer, limit: usize) -> Result<(Option<R>, usize), Error> {
    scalar_output_with(reducer, limit, decode_record)
}

fn scalar_output_with<T>(
    reducer: Reducer,
    limit: usize,
    decode: impl FnOnce(&[u8]) -> Result<T, Error>,
) -> Result<(Option<T>, usize), Error> {
    let Some(bytes) = reducer.finish(false)?.into_value()? else {
        return Ok((None, 0));
    };
    let mut used = 0;
    admit_output(bytes.len(), limit, &mut used)?;

    Ok((Some(decode(&bytes)?), used))
}

impl QueryPage<Vec<u8>> {
    fn into_aggregate<T>(self, value: T, output_bytes: usize) -> Aggregate<T> {
        Aggregate {
            value,
            examined: self.examined,
            fetched: self.fetched,
            output_bytes,
        }
    }
}

fn decode_group_count<K: Value>(key: &[u8], result: Completed) -> Result<GroupCount<K>, Error> {
    Ok(GroupCount {
        key: decode_record(key)?,
        count: result.into_count()?,
    })
}

fn decode_group_value<K: Value, R: Value>(
    key: &[u8],
    result: Completed,
) -> Result<GroupValue<K, R>, Error> {
    let value = result.into_value()?;

    Ok(GroupValue {
        key: decode_record(key)?,
        value: value.as_deref().map(decode_record).transpose()?,
    })
}

// Closed choices over delivered reducers and one grouping table, not user extensions.
pub(super) enum Accumulator<'a> {
    // A synchronous threshold can finish on the last required matching row.
    Until(&'a mut u64),
    Scalar(&'a mut Reducer),
    Groups(&'a mut Groups),
}
impl Accumulator<'_> {
    pub(super) fn needs_spans(&self) -> bool {
        !matches!(
            self,
            Self::Until(_)
                | Self::Scalar(
                    Reducer::Numeric(_)
                        | Reducer::Count { presence: None, .. }
                        | Reducer::Distinct { .. }
                )
        )
    }

    pub(super) fn push(
        &mut self,
        entity: &EntitySchema,
        values: &[IndexValue<'_>],
        bytes: &[u8],
        spans: &[FieldSpan],
        scratch: &mut Vec<u8>,
    ) -> Result<ControlFlow<()>, Error> {
        match self {
            Self::Until(remaining) => {
                **remaining -= 1;

                if **remaining == 0 {
                    return Ok(ControlFlow::Break(()));
                }
            }
            Self::Scalar(state) => {
                state.push(entity, values, bytes, spans, scratch, MAX_STATE_BYTES)?
            }
            Self::Groups(state) => state.push(entity, values, bytes, spans, scratch)?,
        }
        Ok(ControlFlow::Continue(()))
    }
}

#[derive(Clone, Copy)]
pub(super) enum Extremum {
    Min,
    Max,
}

#[derive(Clone)]
pub(super) struct EncodedValue {
    comparison_key: Vec<u8>,
    record_bytes: Vec<u8>,
}

impl EncodedValue {
    fn retained_bytes(&self) -> usize {
        self.comparison_key.capacity() + self.record_bytes.capacity()
    }
}

#[derive(Clone)]
pub(super) enum Reducer {
    Keys(u8),
    Numeric(numeric::NumericAggregate),
    Distinct {
        mask: u32,
        seen: DistinctKeys,
        key_bytes: usize,
    },
    Count {
        presence: Option<usize>,
        total: u64,
    },
    Extremum {
        position: usize,
        kind: Extremum,
        selected: Option<EncodedValue>,
    },
}
impl Reducer {
    fn distinct(mask: u32) -> Self {
        Self::Distinct {
            mask,
            seen: DistinctKeys::new(),
            key_bytes: 0,
        }
    }

    fn extremum(entity: &EntitySchema, mask: u32, kind: Extremum) -> Result<Self, Error> {
        if mask.count_ones() != 1 {
            return Err(Error::InvalidQuery);
        }
        let position = mask.trailing_zeros() as usize;
        if !key::supports(entity.fields[position].value) {
            return Err(Error::InvalidQuery);
        }

        Ok(Self::Extremum {
            position,
            kind,
            selected: None,
        })
    }

    fn retained_bytes(&self) -> usize {
        match self {
            Self::Keys(_) => 0,
            Self::Numeric(state) => state.retained_bytes(),
            Self::Count { .. } => 8,
            Self::Distinct { key_bytes, .. } => 8 + key_bytes,
            Self::Extremum { selected, .. } => {
                selected.as_ref().map_or(0, EncodedValue::retained_bytes)
            }
        }
    }

    fn finish(self, needs_numeric_key: bool) -> Result<Completed, Error> {
        match self {
            Self::Keys(_) => Ok(Completed::Key),
            Self::Count { total, .. } => Ok(Completed::Count(total)),
            Self::Distinct { seen, .. } => Ok(Completed::Count(seen.len() as u64)),
            Self::Extremum { selected, .. } => Ok(Completed::Value(selected)),
            Self::Numeric(state) => state.finish(needs_numeric_key),
        }
    }

    fn push(
        &mut self,
        entity: &EntitySchema,
        values: &[IndexValue<'_>],
        bytes: &[u8],
        spans: &[FieldSpan],
        scratch: &mut Vec<u8>,
        allowance: usize,
    ) -> Result<(), Error> {
        match self {
            Self::Keys(_) => {}
            Self::Numeric(state) => state.push(values)?,
            Self::Distinct {
                mask,
                seen,
                key_bytes,
            } => {
                comparison_key(entity, *mask, values, scratch)?;
                if let Err(position) =
                    seen.binary_search_by(|key| key.as_ref().cmp(scratch.as_slice()))
                {
                    let size = scratch.len();
                    if seen.len() == MAX_DISTINCT_VALUES || 8 + *key_bytes + size > allowance {
                        return Err(Error::Limit);
                    }
                    seen.insert(position, Box::from(scratch.as_slice()));
                    *key_bytes += size;
                }
            }
            Self::Count { presence, total } => {
                *total += u64::from(presence.is_none_or(|i| spans[i].slice(bytes)[0] != 0));
            }
            Self::Extremum {
                position,
                kind,
                selected,
            } => {
                let value = values[*position];
                if value == IndexValue::Absent {
                    return Ok(());
                }
                scratch.clear();
                value.append_component(entity.fields[*position].optional, scratch);
                if scratch.len() > MAX_COMPARISON_KEY {
                    return Err(Error::Limit);
                }
                if selected.as_ref().is_none_or(|old| {
                    if matches!(kind, Extremum::Max) {
                        scratch.as_slice() > old.comparison_key.as_slice()
                    } else {
                        scratch.as_slice() < old.comparison_key.as_slice()
                    }
                }) {
                    let output = spans[*position].slice(bytes);
                    if let Some(old) = selected
                        && old.comparison_key.len() == scratch.len()
                        && old.record_bytes.len() == output.len()
                    {
                        // Equal-sized replacement uses the already charged buffers.
                        old.comparison_key.copy_from_slice(scratch);
                        old.record_bytes.copy_from_slice(output);
                        return Ok(());
                    }
                    if scratch.len() + output.len() > allowance {
                        return Err(Error::Limit);
                    }
                    // Copy only a winner, after admitting its replacement charge.
                    let winner = EncodedValue {
                        comparison_key: scratch.as_slice().to_vec(),
                        record_bytes: output.to_vec(),
                    };
                    if winner.retained_bytes() > allowance {
                        return Err(Error::Limit);
                    }
                    *selected = Some(winner);
                }
            }
        }

        Ok(())
    }
}

// Completed results cannot be advanced. All numeric range checks precede selection.
enum Completed {
    Summary {
        count: u64,
        sum: Option<Box<[u8]>>,
        average: Option<Box<[u8]>>,
        sort_key: Option<Box<[u8]>>,
    },
    Key,
    Count(u64),
    Value(Option<EncodedValue>),
}
impl Completed {
    fn encoded_len(&self) -> usize {
        match self {
            Self::Summary { sum, average, .. } => {
                8 + sum.as_deref().map_or(0, <[u8]>::len)
                    + average.as_deref().map_or(0, <[u8]>::len)
            }
            Self::Key => 0,
            Self::Count(_) => 8,
            Self::Value(value) => value.as_ref().map_or(0, |value| value.record_bytes.len()),
        }
    }
    // Counts need only eight stack bytes; extrema borrow their retained ordered key.
    fn result_key<'a>(&'a self, scratch: &'a mut [u8; 8]) -> Option<&'a [u8]> {
        match self {
            Self::Summary { sort_key, .. } => sort_key.as_deref(),
            Self::Key => None,
            Self::Count(total) => {
                *scratch = total.to_be_bytes();

                Some(scratch)
            }
            Self::Value(selected) => selected
                .as_ref()
                .map(|value| value.comparison_key.as_slice()),
        }
    }

    fn retained_bytes(&self) -> usize {
        match self {
            Self::Summary { sort_key, .. } => {
                self.encoded_len() + sort_key.as_deref().map_or(0, <[u8]>::len)
            }
            Self::Key => 0,
            Self::Count(_) => 8,
            Self::Value(value) => value.as_ref().map_or(0, EncodedValue::retained_bytes),
        }
    }

    fn into_count(self) -> Result<u64, Error> {
        match self {
            Self::Count(count) => Ok(count),
            _ => Err(Error::Corrupt),
        }
    }

    fn into_value(self) -> Result<Option<Vec<u8>>, Error> {
        match self {
            Self::Value(value) => Ok(value.map(|value| value.record_bytes)),
            _ => Err(Error::Corrupt),
        }
    }
}

pub(super) struct Groups {
    summary_sum: Option<ValueSchema>,
    selection: Selection,
    mask: u32,
    // Never advanced: each new group receives its own empty reducer state.
    initial: Reducer,
    rows: BTreeMap<Box<[u8]>, (Vec<u8>, Reducer)>,
    state_bytes: usize,
}
impl Groups {
    fn max_keys(&self) -> usize {
        if matches!(self.initial, Reducer::Keys(_)) {
            usize::from(u8::MAX)
        } else {
            MAX_GROUPS
        }
    }

    // Ordinals are assigned densely on first insertion or while restoring the checkpoint.
    fn first_occurrences(&self) -> Result<Vec<&[u8]>, Error> {
        let mut ordered = vec![&[][..]; self.rows.len()];
        for (bytes, reducer) in self.rows.values() {
            let Reducer::Keys(position) = reducer else {
                return Err(Error::Corrupt);
            };
            ordered[usize::from(*position)] = bytes;
        }
        Ok(ordered)
    }

    fn into_output(self, limit: usize) -> Result<Vec<(Vec<u8>, Completed)>, Error> {
        // Accumulation has completed. Output filtering cannot relax input/state bounds.
        let mut state_bytes = self.state_bytes;
        let needs_value_key = !self.selection.predicates.is_empty()
            || matches!(
                self.selection.order,
                GroupOrder::AggregateAscending | GroupOrder::AggregateDescending
            );
        let finalized = self.rows.into_values().map(|(record, reducer)| {
            let previous = reducer.retained_bytes();
            let (result, accepted) = if let Some(sum) = self.summary_sum {
                let Reducer::Numeric(state) = reducer else {
                    return Err(Error::Corrupt);
                };
                state.finish_summary(sum, &self.selection)?
            } else {
                let result = reducer.finish(needs_value_key)?;
                let mut scratch = [0; 8];
                let key = result.result_key(&mut scratch);
                let accepted = self.selection.accepts(|_| key);
                (result, accepted)
            };
            state_bytes = state_bytes - previous + result.retained_bytes();
            if state_bytes > MAX_STATE_BYTES {
                return Err(Error::Limit);
            }
            Ok(accepted.then_some((record, result)))
        });
        self.selection.order.retain_rows(finalized, limit)
    }

    fn push(
        &mut self,
        entity: &EntitySchema,
        values: &[IndexValue<'_>],
        bytes: &[u8],
        spans: &[FieldSpan],
        scratch: &mut Vec<u8>,
    ) -> Result<(), Error> {
        comparison_key(entity, self.mask, values, scratch)?;
        let available = MAX_STATE_BYTES - self.state_bytes;
        if let Some((_, reducer)) = self.rows.get_mut(scratch.as_slice()) {
            let previous = reducer.retained_bytes();
            reducer.push(entity, values, bytes, spans, scratch, available + previous)?;
            self.state_bytes = self.state_bytes - previous + reducer.retained_bytes();
            return Ok(());
        }

        let count = self.rows.len();
        let size = projection_size(spans, self.mask);
        let base = scratch.len() + size;
        if count == self.max_keys() || base + self.initial.retained_bytes() > available {
            return Err(Error::Limit);
        }
        // The reducer can reuse scratch as soon as the new group's key is owned.
        let key = Box::<[u8]>::from(scratch.as_slice());
        let mut reducer = self.initial.clone();
        if let Reducer::Keys(position) = &mut reducer {
            *position = count as u8;
        }
        reducer.push(entity, values, bytes, spans, scratch, available - base)?;
        let output = copy_projection(bytes, spans, self.mask, size);
        // Map/set nodes and fixed bookkeeping are independently bounded by the
        // group and per-group distinct cardinality caps.
        let retained = key.len() + output.capacity() + reducer.retained_bytes();
        if retained > available {
            return Err(Error::Limit);
        }
        self.state_bytes += retained;
        self.rows.insert(key, (output, reducer));

        Ok(())
    }
}

impl GroupOrder {
    fn retain_rows(
        self,
        finalized: impl ExactSizeIterator<Item = Result<Option<(Vec<u8>, Completed)>, Error>>,
        limit: usize,
    ) -> Result<Vec<(Vec<u8>, Completed)>, Error> {
        let total = finalized.len();
        let key_order = matches!(self, GroupOrder::Key | GroupOrder::KeyDescending);
        let bounded_rank = !key_order && limit < total;
        let compare = |a: &Completed, b: &Completed| {
            let (mut sa, mut sb) = ([0; 8], [0; 8]);
            let order = match (self, a, b) {
                (
                    GroupOrder::Summary(SummaryMeasure::Count, _),
                    Completed::Summary { count: left, .. },
                    Completed::Summary { count: right, .. },
                ) => left.cmp(right),
                _ => a.result_key(&mut sa).cmp(&b.result_key(&mut sb)),
            };
            if matches!(
                self,
                GroupOrder::AggregateDescending
                    | GroupOrder::Summary(_, super::SortDirection::Descending)
            ) {
                order.reverse()
            } else {
                order
            }
        };
        let retain = limit.min(total);
        let mut rows = Vec::with_capacity(retain);
        let mut oldest = 0;
        for row in finalized {
            let Some((record, result)) = row? else {
                continue;
            };
            if bounded_rank {
                // Insert after equal values to keep canonical key order across ties.
                let position = rows.partition_point(|(_, value)| !compare(value, &result).is_gt());
                if position < retain {
                    if rows.len() == retain {
                        rows.pop();
                    }
                    rows.insert(position, (record, result));
                }
            } else if rows.len() < retain {
                rows.push((record, result));
            } else if self == GroupOrder::KeyDescending {
                // The newest qualifying key displaces the smallest retained key.
                rows[oldest] = (record, result);
                oldest = (oldest + 1) % retain;
            }
        }
        if self == GroupOrder::KeyDescending {
            rows.rotate_left(oldest);
            rows.reverse();
        } else if !key_order && !bounded_rank {
            // Stable sorting preserves the map's ascending key order on equal results.
            rows.sort_by(|(_, a), (_, b)| compare(a, b));
        }

        Ok(rows)
    }
}
