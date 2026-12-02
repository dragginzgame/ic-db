//! Read-only diagnostics for fluent page queries.

use super::{Comparison, Plan, PlanOutput, Projection, Query, QueryOperand, order, range};
use crate::{Entity, Error, IndexValue};
use ic_storage::Memory;
use std::ops::Bound;

/// One logical term in an explained clause.
#[derive(Debug, PartialEq, Eq)]
pub struct PlanPredicate<'a> {
    /// Left operand's schema path.
    pub field: &'a str,
    /// Comparison applied to the operands.
    pub comparison: Comparison,
    /// Right operand of the comparison.
    pub operand: QueryOperand<'a>,
}

/// Encoded bounds of the physical scan, after applying any cursor.
#[derive(Debug, PartialEq, Eq)]
pub struct ScanBounds {
    /// Lowest admitted storage key.
    pub lower: Bound<Vec<u8>>,
    /// Highest admitted storage key.
    pub upper: Bound<Vec<u8>>,
}

/// The admitted fetch plan. Actual work is reported by the executed query page.
#[derive(Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct QueryPlan<'a> {
    /// Equality-prefix indexes merged in primary-key order, one per distinct prefix.
    pub union_indexes: Vec<&'static str>,
    /// Single secondary access path, when selected. For a merge, see `union_indexes`.
    pub index: Option<&'static str>,
    /// Leading key fields fixed by the query, in physical order.
    pub equality_prefix: Vec<(&'static str, IndexValue<'a>)>,
    /// Clauses used to bound the next key component. A disjunction can also
    /// remain residual when the range spans gaps between its alternatives.
    pub range_predicates: Vec<Vec<PlanPredicate<'a>>>,
    /// Final encoded storage key endpoints, including continuation. None is a proven empty range.
    /// For a merge these are primary-key bounds applied to each equality prefix.
    pub bounds: Option<ScanBounds>,
    /// Scan direction before any bounded sort.
    pub descending: bool,
    /// Whether results require an in-memory sort within the query's work limit.
    pub requires_sort: bool,
    /// Clauses requiring a row check. Alternatives within each clause are ORed.
    pub residual: Vec<Vec<PlanPredicate<'a>>>,
}

impl<'a, E: Entity, M: Memory> Query<'a, E, M> {
    /// Explain the page that [`Self::fetch`] would read, without visiting stored rows or indexes.
    /// # Errors
    /// Returns ordinary schema, query, cursor or session borrow admission errors.
    pub fn explain(&self) -> Result<QueryPlan<'a>, Error> {
        self.explain_page(None)
    }

    /// Explain a named record projection as admitted by [`Self::fetch_as`].
    /// # Errors
    /// Returns ordinary query or incompatible projection errors.
    pub fn explain_as<R: crate::Value>(&self) -> Result<QueryPlan<'a>, Error> {
        self.explain_page(Some(Projection::Record(R::definition())))
    }

    pub(super) fn explain_page(
        &self,
        projection: Option<Projection<'_>>,
    ) -> Result<QueryPlan<'a>, Error> {
        let db = self.db.read()?;
        let entity = E::SCHEMA;
        db.schema.admits(entity)?;
        let request = &self.request;
        let plan = Plan::admit(
            entity,
            request,
            db.schema.fingerprint(),
            db.incarnation,
            projection,
            PlanOutput::Rows,
        )?;
        let bounds = range::bounds(entity, request, &plan)?.map(|(low, high)| ScanBounds {
            lower: low.map(|k| k.to_vec()),
            upper: high.map(|k| k.to_vec()),
        });
        let predicates = |clause: &[super::Predicate<'a>]| {
            clause
                .iter()
                .map(|p| PlanPredicate {
                    field: p.field,
                    comparison: p.comparison,
                    operand: p.operand,
                })
                .collect::<Vec<_>>()
        };
        let mut equality_prefix = Vec::new();
        if let Some(index) = plan.index {
            for &field in &index.fields[..plan.fixed_components] {
                let value = order::fixed_prefix_value(entity, request, &plan, field)
                    .ok_or(Error::InvalidQuery)?;
                equality_prefix.push((field, value));
            }
        } else {
            equality_prefix.extend(super::fixed::prefix(entity.primary_key, entity, request));
        }
        let scan_prefix = range::ScanPrefix::new(entity, request, &plan);
        let mut range_predicates = Vec::new();
        let mut residual = Vec::new();
        for (clause, terms) in request.clauses().zip(plan.clauses()) {
            if range::bounds_clause(entity, &plan, &scan_prefix, terms)? {
                range_predicates.push(predicates(clause));
            }
            if !order::clause_covered(
                entity,
                (plan.index, plan.fixed_components, plan.prefix.len()),
                clause,
                terms,
                &|name| {
                    equality_prefix
                        .iter()
                        .find(|(field, _)| *field == name)
                        .map(|(_, value)| *value)
                },
            ) && !scan_prefix.tail_proves_clause(entity, terms)
            {
                residual.push(predicates(clause));
            }
        }
        Ok(QueryPlan {
            union_indexes: plan.union.iter().map(|prefix| prefix.index).collect(),
            index: plan.index.map(|index| index.name),
            equality_prefix,
            range_predicates,
            bounds,
            descending: plan.descending,
            requires_sort: plan.sort.is_some(),
            residual,
        })
    }
}
