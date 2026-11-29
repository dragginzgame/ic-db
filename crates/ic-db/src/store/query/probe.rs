//! Exact membership probes for count and existence on complete physical keys.

use super::{
    Comparison, Plan, Request, TermOperand,
    aggregate::{Accumulator, Aggregate},
};
use crate::{EntitySchema, Error};
use ic_storage::Memory;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum MemberProbe {
    CountKeys,
    CountWithRows,
    ValidateRows,
}

struct Candidate<'a, 'r, 'v> {
    key: &'a [u8],
    value: &'r crate::IndexValue<'v>,
    needs_row: bool,
}

struct ProbeKey<'a> {
    components: [&'a [u8]; 3],
    needs_row: bool,
}

pub(super) fn probe_members<M: Memory>(
    source: &super::QuerySource<'_, M>,
    entity: &EntitySchema,
    request: &Request<'_>,
    plan: &Plan<'_>,
    mode: MemberProbe,
    stop: u64,
) -> Result<Option<Aggregate<u64>>, Error> {
    let Some(members) = point_members(entity, plan, request, mode != MemberProbe::CountKeys) else {
        return Ok(None);
    };
    let db = source.read()?;
    let mut count = 0;
    let mut examined = 0;
    let mut fetched = 0;
    for ProbeKey {
        components,
        needs_row,
    } in members
    {
        examined += 1;
        let key = crate::store_key::StoreKey::new(components.concat())?;
        if needs_row || mode == MemberProbe::ValidateRows {
            let mut remaining = 1;
            let bounds = (
                std::ops::Bound::Included(key.clone()),
                std::ops::Bound::Included(key),
            );
            let page = super::execute_inner(
                &db.map,
                entity,
                request,
                plan,
                Some(bounds),
                Some(&mut Accumulator::Until(&mut remaining)),
                None,
            )?;
            count += 1 - remaining;
            fetched += page.fetched;
        } else {
            count += u64::from(db.map.contains_key(&key));
        }
        if count == stop {
            break;
        }
    }

    Ok(Some(Aggregate {
        value: count,
        examined,
        fetched,
        output_bytes: 8,
    }))
}

// Membership on the last component of a physical key supplies all possible keys. Other
// key-only clauses can narrow that set before we spend any storage probes.
fn point_members<'a>(
    entity: &EntitySchema,
    plan: &'a Plan<'_>,
    request: &Request<'_>,
    allow_row_checks: bool,
) -> Option<impl ExactSizeIterator<Item = ProbeKey<'a>>> {
    if plan.terms.len() < 2 {
        return None;
    }
    let (position, repeat_owner) = match plan.index {
        None => (plan.primary, false),
        Some(index) if index.is_unique_lookup(plan.fixed_components + 1) => (
            entity.field_position(index.fields[plan.fixed_components])?,
            false,
        ),
        // Non-unique keys end with the owner ID, even when it is also a declared field.
        Some(index) if !index.unique => match index.fields.get(plan.fixed_components..)? {
            [] => (plan.primary, false),
            [last] if *last == entity.primary_key => (plan.primary, true),
            _ => return None,
        },
        Some(_) => return None,
    };
    let field = entity.fields[position].name;
    let (seed_index, (seed, literals)) =
        plan.clauses()
            .zip(request.clauses())
            .enumerate()
            .find(|(_, (clause, _))| {
                clause.len() > 1
                    && clause.iter().all(|term| {
                        term.position == position
                            && term.comparison == Comparison::Eq
                            && matches!(term.operand, TermOperand::Literal { .. })
                    })
            })?;
    let fixed = super::order::transferred_equality(entity, request, field);
    let mut members: Vec<Candidate<'_, '_, '_>> = Vec::new();
    for (term, predicate) in seed.iter().zip(literals) {
        let TermOperand::Literal { bytes, absent } = &term.operand else {
            return None;
        };
        let super::QueryOperand::Literal(value) = &predicate.operand else {
            return None;
        };
        if fixed.is_some_and(|fixed| !super::equal_values(fixed, *value)) {
            continue;
        }
        let key = bytes.as_slice();
        if *absent {
            // An admitted present-only index has no physical key for absence.
            plan.index.filter(|index| index.present_only)?;
            continue;
        }
        // This is an exact, complete key. One too large to store cannot match.
        if plan.prefix.len() + key.len() * (1 + usize::from(repeat_owner))
            > crate::MAX_INDEX_KEY_BYTES
        {
            continue;
        }
        // Keep physical key order so existence stops at the same first candidate as a scan.
        if let Err(at) = members.binary_search_by_key(&key, |candidate| candidate.key) {
            members.insert(
                at,
                Candidate {
                    key,
                    value,
                    needs_row: false,
                },
            );
        }
    }
    for (i, (clause, terms)) in request.clauses().zip(plan.clauses()).enumerate() {
        if i == seed_index {
            continue;
        }
        members.retain_mut(|candidate| {
            let lookup = |name: &str| {
                if name == field {
                    Some(*candidate.value)
                } else {
                    super::order::fixed_prefix_value(entity, request, plan, name)
                }
            };
            let mut needs_row = false;
            for (predicate, term) in clause.iter().zip(terms) {
                // Same-field literal bounds already have the candidate's key framing.
                let result = if term.position == position
                    && term.comparison.is_relational()
                    && let TermOperand::Literal { bytes, absent } = &term.operand
                {
                    Some(term.comparison.accepts(
                        Some(candidate.key),
                        (!absent).then_some(bytes.as_slice()),
                        entity.fields[position].optional,
                    ))
                } else {
                    super::order::fixed_comparison(entity, predicate, &lookup)
                };
                match result {
                    Some(true) => return true,
                    Some(false) => {}
                    None => needs_row = true,
                }
            }
            // A later mandatory clause may still exclude a candidate that needs its row.
            candidate.needs_row |= needs_row;
            needs_row
        });
    }
    if members.len() > request.work {
        return None;
    }
    if members.iter().any(|candidate| candidate.needs_row) {
        if !allow_row_checks {
            return None;
        }
        // Probes bypass range construction. Apply its contradiction check before
        // reading owners for predicates the individual keys could not settle.
        if super::range::empty_input(entity, request, plan) {
            members.clear();
        }
    }
    Some(members.into_iter().map(move |candidate| {
        let suffix = if repeat_owner { candidate.key } else { &[] };
        ProbeKey {
            components: [plan.prefix.as_slice(), candidate.key, suffix],
            needs_row: candidate.needs_row,
        }
    }))
}
