//! Query-local proofs of fixed field values for access paths, DISTINCT and aggregates.
use super::{Comparison, Plan, Predicate, QueryOperand, Request, consecutive_values, equal_values};
use crate::{EntitySchema, IndexValue};

impl<'a> Request<'a> {
    // Every surviving alternative must fix the same field to the same value.
    pub(super) fn fixed_equalities<'r>(
        &'r self,
        entity: &'r EntitySchema,
    ) -> impl Iterator<Item = (&'a str, IndexValue<'a>)> + 'r {
        self.clauses().filter_map(move |clause| {
            let (predicate, rest) = clause.split_first()?;
            if rest.is_empty() {
                predicate
                    .fixed_equality(entity)
                    .or_else(|| self.equality_from_bounds(predicate))
            } else {
                self.equality_from_alternatives(entity, predicate, rest)
            }
        })
    }

    fn equality_from_alternatives(
        &self,
        entity: &EntitySchema,
        predicate: &Predicate<'a>,
        rest: &[Predicate<'a>],
    ) -> Option<(&'a str, IndexValue<'a>)> {
        let mut candidate = predicate.fixed_equality(entity)?;
        for alternative in rest {
            let other = alternative.fixed_equality(entity)?;
            if candidate.0 != other.0 {
                return None;
            }
            if equal_values(candidate.1, other.1) {
                continue;
            }
            if self.predicates.len() == rest.len() + 1 {
                return None;
            }
            if self.excludes_literal(other.0, other.1) {
                continue;
            }
            if !self.excludes_literal(candidate.0, candidate.1) {
                return None;
            }
            candidate = other;
        }
        // If every alternative was excluded, the retained candidate
        // contradicts a mandatory clause during admission.
        Some(candidate)
    }

    fn equality_from_bounds(&self, predicate: &Predicate<'a>) -> Option<(&'a str, IndexValue<'a>)> {
        // A mandatory lower and upper bound can isolate one value. Keep the original terms
        // for row evaluation and continuation identity.
        let QueryOperand::Literal(value) = predicate.operand else {
            return None;
        };
        let lower = match predicate.comparison {
            Comparison::Ge => value,
            Comparison::Gt if self.predicates.len() > 1 => value.discrete_successor()?,
            _ => return None,
        };
        self.mandatory_predicates()
            .any(|upper| {
                if upper.field != predicate.field {
                    return false;
                }
                match (upper.comparison, upper.operand) {
                    (Comparison::Le, QueryOperand::Literal(value)) => equal_values(lower, value),
                    (Comparison::Lt, QueryOperand::Literal(value)) => {
                        consecutive_values(lower, value)
                    }
                    _ => false,
                }
            })
            .then_some((predicate.field, lower))
    }

    fn excludes_literal(&self, field: &str, value: IndexValue<'_>) -> bool {
        // One mandatory clause rules out a candidate only if every alternative
        // rejects that value on this field. Other fields can still satisfy an OR.
        self.clauses().any(|clause| {
            clause.iter().all(|predicate| {
                if predicate.field != field {
                    return false;
                }
                let QueryOperand::Literal(literal) = predicate.operand else {
                    return false;
                };
                predicate.comparison.is_relational()
                    && predicate.comparison.accepts_fixed_values(value, literal) == Some(false)
            })
        })
    }
}

/// Only consecutive fixed components constrain the physical primary-key prefix.
pub(super) fn primary_prefix<'r, 'a>(
    entity: &'r EntitySchema,
    request: &'r Request<'a>,
) -> impl Iterator<Item = (&'static str, IndexValue<'a>)> + 'r
where
    'a: 'r,
{
    entity
        .primary_key
        .iter()
        .map_while(move |&name| Some((name, value(entity, request, name)?)))
}

pub(super) fn value<'a>(
    entity: &EntitySchema,
    request: &Request<'a>,
    field: &str,
) -> Option<IndexValue<'a>> {
    direct_equality(entity, request, field).or_else(|| transferred_equality(entity, request, field))
}

fn direct_equality<'a>(
    entity: &EntitySchema,
    request: &Request<'a>,
    field: &str,
) -> Option<IndexValue<'a>> {
    if let Some((index, values)) = &request.index
        && let Some(value) = prefix_value(entity.index_by_name(index)?.fields, values, field)
    {
        return Some(value);
    }
    // Member reads return absence before decoding children of an absent record.
    let parent = std::cell::LazyCell::new(|| {
        entity
            .record_member(field)
            .map(|(slot, _)| entity.fields[slot].name)
    });
    request.fixed_equalities(entity).find_map(|(name, value)| {
        let fixes_field = name == field || (value == IndexValue::Absent && *parent == Some(name));
        fixes_field.then_some(value)
    })
}

// Transfer a fixed value through one mandatory field equality. The physical
// primary range and automatic secondary prefixes consume this same proof.
pub(super) fn transferred_equality<'a>(
    entity: &EntitySchema,
    request: &Request<'a>,
    field: &str,
) -> Option<IndexValue<'a>> {
    if request.predicates.len() < 2
        && request
            .index
            .as_ref()
            .is_none_or(|(_, values)| values.is_empty())
    {
        return None;
    }
    equality_transfers(request)
        .filter(|&(_, target)| target == field)
        .find_map(|(source, target)| {
            let value = direct_equality(entity, request, source)?;
            // Comparable fields may have different byte limits or decimal scales.
            let field = entity.index_field(target)?;
            value.admit(field.value, field.optional).ok()?;
            Some(value)
        })
}

// Each mandatory equality can carry a directly fixed operand in either direction.
pub(super) fn equality_transfers<'a>(
    request: &Request<'a>,
) -> impl Iterator<Item = (&'a str, &'a str)> {
    request
        .mandatory_predicates()
        .filter_map(|predicate| {
            let QueryOperand::Field(right) = predicate.operand else {
                return None;
            };
            (predicate.comparison == Comparison::Eq)
                .then_some([(predicate.field, right), (right, predicate.field)])
        })
        .flatten()
}

// A fixed member does not fix its parent. Only complete top-level fields
// can be omitted from a projected tuple's comparison key.
pub(super) fn fixed_fields(entity: &EntitySchema, request: &Request<'_>, plan: &Plan<'_>) -> u32 {
    let prefix = plan
        .index
        .map_or(&[][..], |index| &index.fields[..plan.fixed_components]);
    let mut fields = prefix
        .iter()
        .filter_map(|name| entity.field_position(name))
        .fold(0, |mask, pos| mask | (1 << pos));
    // Only the admitted prefix and operands of predicates can fix a field.
    // Ask the same proof as path selection once per remaining candidate.
    let mut candidates = 0;
    for term in &plan.terms {
        candidates |= 1 << term.field.position;
        if let super::TermOperand::Field(peer) = term.operand {
            candidates |= 1 << peer.position;
        }
    }
    for pos in super::set_bit_positions(candidates & !fields) {
        if value(entity, request, entity.fields[pos].name).is_some() {
            fields |= 1 << pos;
        }
    }
    fields
}

// Only supplied prefix components have a fixed value.
pub(super) fn prefix_value<'a>(
    fields: &[&str],
    values: &[IndexValue<'a>],
    field: &str,
) -> Option<IndexValue<'a>> {
    fields
        .iter()
        .zip(values)
        .find_map(|(name, value)| (*name == field).then_some(*value))
}
