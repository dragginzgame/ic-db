//! Tighten the selected traversal by mandatory leading-key predicates and continuation.
//! Uses the admitted fixed prefix; this does not select new paths.

use super::{Comparison, Plan, Request, Term, TermOperand};
use crate::{EntitySchema, Error, IndexSchema, store_key::StoreKey};
use std::{cmp::Ordering, ops::Bound};

pub(super) type Bounds = (Bound<StoreKey>, Bound<StoreKey>);

// Check the final physical bounds, including any cursor and predicate tightening.
pub(super) fn exact_key(bounds: &Bounds) -> Option<&StoreKey> {
    match bounds {
        (Bound::Included(low), Bound::Included(high)) if low == high => Some(low),
        _ => None,
    }
}

// A closed range containing one physical key needs no iterator seek or lookahead.
pub(super) fn entries<'a, M: ic_storage::Memory>(
    map: &'a super::Map<M>,
    bounds: &'a Bounds,
    descending: bool,
    keys_only: bool,
) -> impl FnMut() -> Option<(StoreKey, Vec<u8>)> + 'a {
    enum Scan<P, R> {
        Point(P),
        Range(R),
    }
    let mut scan = match exact_key(bounds) {
        Some(key) => Scan::Point(Some(key)),
        None => Scan::Range(map.range((bounds.0.as_ref(), bounds.1.as_ref()))),
    };
    move || match &mut scan {
        Scan::Point(key) => {
            let key = key.take()?;
            if keys_only {
                map.contains_key(key).then(|| (key.clone(), Vec::new()))
            } else {
                map.get(key).map(|bytes| (key.clone(), bytes))
            }
        }
        Scan::Range(entries) => {
            if keys_only {
                let key = if descending {
                    entries.next_back_key()
                } else {
                    entries.next_key()
                }?;
                return Some((key, Vec::new()));
            }
            let entry = if descending {
                entries.next_back()
            } else {
                entries.next()
            }?;
            Some(entry.into_pair())
        }
    }
}

// Only an inclusive endpoint can be observed as the final physical map key.
pub(super) fn terminal_key(bounds: &Bounds, descending: bool) -> Option<&StoreKey> {
    match if descending { &bounds.0 } else { &bounds.1 } {
        Bound::Included(key) => Some(key),
        _ => None,
    }
}

// Skip an entire encoded prefix, including every trailing component/owner.
// Namespace framing guarantees a successor, even for all-FF component bytes.
pub(super) fn successor(mut bytes: Vec<u8>) -> Result<Vec<u8>, Error> {
    while bytes.last() == Some(&255) {
        bytes.pop();
    }
    *bytes.last_mut().ok_or(Error::InvalidQuery)? += 1;

    Ok(bytes)
}

struct Endpoint {
    key: StoreKey,
    inclusive: bool,
}
impl Endpoint {
    // Equal endpoints tighten only toward exclusion, at either end of a range.
    fn tighten(&mut self, key: StoreKey, inclusive: bool, direction: Ordering) {
        let order = key.cmp(&self.key);
        if order == direction || (order == Ordering::Equal && !inclusive) {
            *self = Self { key, inclusive };
        }
    }

    fn into_bound(self) -> Bound<StoreKey> {
        if self.inclusive {
            Bound::Included(self.key)
        } else {
            Bound::Excluded(self.key)
        }
    }
}

fn literal<'a>(term: &'a Term<'_>) -> Option<&'a [u8]> {
    match &term.operand {
        TermOperand::Literal { bytes, .. } => Some(bytes),
        _ => None,
    }
}

#[derive(Clone, Copy)]
struct Component<'a> {
    name: &'a str,
    has_suffix: bool,
}

impl Component<'_> {
    // Only a singleton can use a partial component such as the optional-present tag.
    fn operand<'a>(
        self,
        entity: &EntitySchema,
        term: &'a Term<'a>,
        prefix_len: usize,
        clause: ClauseKind,
    ) -> Result<Option<(Comparison, &'a [u8])>, Error> {
        if !term.field.matches_path(entity, self.name) {
            return Ok(None);
        }
        let partial = matches!(clause, ClauseKind::Singleton);
        let (comparison, bytes): (_, &[u8]) = match &term.operand {
            _ if partial && term.tests_presence && term.field.optional(entity) => {
                (Comparison::Ge, &[1])
            }
            TermOperand::Length(n)
                if term
                    .comparison
                    .empty_length_value(*n, term.field.leaf(entity).value)
                    .is_some() =>
            {
                (
                    Comparison::Eq,
                    crate::key::empty_bytes_component(term.field.optional(entity)),
                )
            }
            TermOperand::Literal { bytes, .. } => match term.comparison {
                Comparison::Eq
                | Comparison::Lt
                | Comparison::Le
                | Comparison::Gt
                | Comparison::Ge => (term.comparison, bytes),
                Comparison::StartsWith if partial => (
                    Comparison::StartsWith,
                    crate::key::bytes_prefix(bytes).ok_or(Error::InvalidQuery)?,
                ),
                _ => return Ok(None),
            },
            _ => return Ok(None),
        };
        Ok((prefix_len + bytes.len() <= crate::MAX_INDEX_KEY_BYTES).then_some((comparison, bytes)))
    }

    fn exact_operand<'a>(
        self,
        entity: &EntitySchema,
        term: &'a Term<'a>,
        prefix_len: usize,
    ) -> Result<Option<&'a [u8]>, Error> {
        Ok(
            match self.operand(entity, term, prefix_len, ClauseKind::Membership)? {
                Some((Comparison::Eq, key)) => Some(key),
                _ => None,
            },
        )
    }
}

#[derive(Clone, Copy)]
enum ClauseKind {
    Singleton,
    Membership,
}

// A non-unique index stores the owner key immediately after all declared
// components. Once they are fixed, owner comparisons bound complete keys.
fn next_field<'a>(
    entity: &'a EntitySchema,
    index: Option<&'a IndexSchema>,
    fixed: usize,
) -> Option<Component<'a>> {
    if let Some(index) = index {
        if let Some(field) = index.fields.get(fixed) {
            return Some(Component {
                name: field,
                has_suffix: !index.is_unique_lookup(fixed + 1),
            });
        }
        if index.unique {
            return None;
        }
    }

    Some(Component {
        name: entity.primary_key[0],
        has_suffix: entity.primary_key.len() > 1,
    })
}

///
/// ClauseBound
/// Encodable restriction on the next physical key component.
///
enum ClauseBound<'a> {
    Single {
        term: &'a Term<'a>,
        comparison: Comparison,
        key: &'a [u8],
    },
    Membership {
        low: &'a [u8],
        high: &'a [u8],
    },
}

impl<'a> ClauseBound<'a> {
    fn for_field(
        entity: &EntitySchema,
        component: Component<'_>,
        clause: &'a [Term],
        prefix_len: usize,
    ) -> Result<Option<Self>, Error> {
        let Some((term, alternatives)) = clause.split_first() else {
            return Ok(None);
        };
        // A disjunction needs exact values. The optional-present tag alone
        // can bound a singleton but cannot identify a member of a set.
        if alternatives.is_empty() {
            return Ok(component
                .operand(entity, term, prefix_len, ClauseKind::Singleton)?
                .map(|(comparison, key)| Self::Single {
                    term,
                    comparison,
                    key,
                }));
        }
        let Some(key) = component.exact_operand(entity, term, prefix_len)? else {
            return Ok(None);
        };
        let (mut low, mut high) = (key, key);
        for term in alternatives {
            let Some(key) = component.exact_operand(entity, term, prefix_len)? else {
                return Ok(None);
            };
            low = low.min(key);
            high = high.max(key);
        }

        Ok(Some(Self::Membership { low, high }))
    }

    // Inclusive endpoints spanning the whole domain save no scan work. A
    // complete-key probe can still skip the unlisted members inside that interval.
    fn restricts_scan(
        self,
        includes_absence: bool,
        can_probe: bool,
        extreme: impl Fn(&[u8], bool) -> bool,
    ) -> bool {
        match self {
            Self::Single { term, .. } if term.tests_presence && !includes_absence => false,
            Self::Single {
                comparison, key, ..
            } => match comparison {
                Comparison::Ge => !extreme(key, false),
                Comparison::Le => includes_absence || !extreme(key, true),
                _ => true,
            },
            Self::Membership { low, high } => {
                can_probe || !(extreme(low, false) && extreme(high, true))
            }
        }
    }
}

#[cfg(feature = "explain")]
pub(super) fn bounds_clause(
    entity: &EntitySchema,
    plan: &Plan<'_>,
    prefix: &ScanPrefix,
    terms: &[Term<'_>],
) -> Result<bool, Error> {
    for (component, len) in [
        (
            next_field(entity, plan.index, plan.fixed_components),
            plan.prefix.len(),
        ),
        (prefix.owner_tail(entity), prefix.bytes.len()),
    ] {
        if let Some(field) = component
            && ClauseBound::for_field(entity, field, terms, len)?.is_some()
        {
            return Ok(true);
        }
    }
    Ok(false)
}

// A membership range can narrow a scan even when gaps still require row checks.
pub(super) fn key_range_proves_clause(
    entity: &EntitySchema,
    index: Option<&IndexSchema>,
    fixed: usize,
    clause: &[Term],
    prefix_len: usize,
) -> bool {
    let Some(component) = next_field(entity, index, fixed) else {
        return false;
    };
    component_proves_clause(entity, component, clause, prefix_len)
}

fn component_proves_clause(
    entity: &EntitySchema,
    component: Component<'_>,
    clause: &[Term],
    prefix_len: usize,
) -> bool {
    match ClauseBound::for_field(entity, component, clause, prefix_len) {
        Ok(Some(ClauseBound::Single { .. })) => true,
        Ok(Some(ClauseBound::Membership { low, high })) => {
            low == high
                || (component.has_suffix
                    && low.len() == high.len()
                    && entity.index_field(component.name).is_some_and(|f| {
                        // Equal-length Subaccounts in a nontrivial run all have tag 1.
                        let field = crate::key::operand_type(f.value);
                        field == crate::FieldType::Subaccount
                            || crate::key::fixed_width(field).is_some()
                    })
                    && complete_key_run(low, high, clause))
        }
        _ => false,
    }
}

// Follow consecutive admitted literals by reference. Carry skips trailing FF
// bytes in the current key and requires zeros in those positions in its successor.
fn complete_key_run<'a>(mut current: &'a [u8], high: &[u8], clause: &'a [Term]) -> bool {
    while current != high {
        let Some(pivot) = current.iter().rposition(|&byte| byte != u8::MAX) else {
            return false;
        };
        let next = clause.iter().filter_map(literal).find(|key| {
            key.len() == current.len()
                && key[..pivot] == current[..pivot]
                && key[pivot] == current[pivot] + 1
                && key[pivot + 1..].iter().all(|&byte| byte == 0)
        });
        let Some(next) = next else { return false };
        current = next;
    }
    true
}

// Rank only bounds the traversal can actually encode on the next index field.
pub(super) fn has_secondary_bound(
    entity: &EntitySchema,
    plan: &Plan<'_>,
    path: &super::order::IndexPath<'_>,
    can_probe: bool,
) -> bool {
    let Some(component) = next_field(entity, Some(path.index), path.fixed) else {
        return false;
    };
    let Some(field) = entity.index_field(component.name) else {
        return false;
    };
    let includes_absence = field.optional && !path.index.present_only;
    let extreme = |key: &[u8], upper: bool| {
        let present = if field.optional {
            match key {
                [0] => return !upper,
                [1, value @ ..] if upper || !includes_absence => value,
                _ => return false,
            }
        } else {
            key
        };
        crate::key::is_fixed_extreme(field.value, present, upper)
    };
    let can_probe = can_probe && !component.has_suffix;
    plan.clauses().any(|clause| {
        ClauseBound::for_field(entity, component, clause, path.prefix.len())
            .ok()
            .flatten()
            .is_some_and(|bound| bound.restricts_scan(includes_absence, can_probe, extreme))
    })
}

// A secondary candidate must retain every restriction the primary scan could seek.
pub(super) fn preserves_primary_bounds(
    entity: &EntitySchema,
    plan: &Plan<'_>,
    path: &super::order::IndexPath<'_>,
    can_probe: bool,
) -> bool {
    let field = entity.fields[plan.primary].value;
    let next = next_field(entity, Some(path.index), path.fixed);
    plan.clauses().all(|clause| {
        let primary_bound = ClauseBound::for_field(
            entity,
            next_field(entity, None, 0).expect("primary key admitted"),
            clause,
            plan.prefix.len(),
        )
        .ok()
        .flatten()
        .is_some_and(|bound| {
            bound.restricts_scan(false, can_probe, |key, upper| {
                crate::key::is_fixed_extreme(field, key, upper)
            })
        });
        !primary_bound
            || next.is_some_and(|component| {
                matches!(
                    ClauseBound::for_field(entity, component, clause, path.prefix.len()),
                    Ok(Some(_))
                )
            })
    })
}

// Only mandatory bounds constrain every result, including when a different
// index supplies the order. Compare the same admitted keys used by traversal.
pub(super) fn empty_input(entity: &EntitySchema, request: &Request<'_>, plan: &Plan<'_>) -> bool {
    if plan.terms.len() >= 2 {
        let endpoints = |inclusive, strict| {
            plan.clauses().filter_map(move |clause| {
                let [term] = clause else { return None };
                if term.comparison != inclusive && term.comparison != strict {
                    return None;
                }
                let TermOperand::Literal { bytes, value } = &term.operand else {
                    return None;
                };
                (*value != crate::IndexValue::Absent).then_some((term, bytes, *value))
            })
        };
        for (lower, start, low) in endpoints(Comparison::Ge, Comparison::Gt) {
            for (upper, end, high) in endpoints(Comparison::Le, Comparison::Lt) {
                if lower.field.position != upper.field.position
                    || lower.field.member.map(|m| m.position())
                        != upper.field.member.map(|m| m.position())
                {
                    continue;
                }
                let strict_lower = lower.comparison == Comparison::Gt;
                let strict_upper = upper.comparison == Comparison::Lt;
                if start > end || (start == end && (strict_lower || strict_upper)) {
                    return true;
                }
                // An open interval between consecutive discrete values is empty.
                if strict_lower && strict_upper && super::consecutive_values(low, high) {
                    return true;
                }
            }
        }
    }
    super::order::has_conflicting_predicates(entity, request, plan.index)
}

// The admitted secondary prefix may be followed by the primary owner. Equal
// leading owner fields shift the next range comparison further into the tuple.
pub(super) struct ScanPrefix {
    bytes: Vec<u8>,
    fixed_owner: usize,
}
impl ScanPrefix {
    pub(super) fn new(entity: &EntitySchema, request: &Request<'_>, plan: &Plan<'_>) -> Self {
        Self::for_path(
            entity,
            request,
            plan.index,
            plan.fixed_components,
            &plan.prefix,
        )
    }

    pub(super) fn for_path(
        entity: &EntitySchema,
        request: &Request<'_>,
        index: Option<&IndexSchema>,
        fixed: usize,
        base: &[u8],
    ) -> Self {
        let mut bytes = base.to_vec();
        let mut fixed_owner = 0;
        if !request.predicates.is_empty()
            && index.is_none_or(|index| !index.unique && fixed == index.fields.len())
        {
            for (_, value) in super::fixed::prefix(entity.primary_key, entity, request) {
                value.append_component(false, &mut bytes);
                fixed_owner += 1;
            }
        }
        Self { bytes, fixed_owner }
    }

    pub(super) fn tail_proves_clause(&self, entity: &EntitySchema, terms: &[Term]) -> bool {
        self.owner_tail(entity).is_some_and(|component| {
            component_proves_clause(entity, component, terms, self.bytes.len())
        })
    }

    fn owner_tail(&self, entity: &EntitySchema) -> Option<Component<'static>> {
        let name = *entity.primary_key.get(self.fixed_owner)?;
        (self.fixed_owner > 0).then_some(Component {
            name,
            has_suffix: self.fixed_owner + 1 < entity.primary_key.len(),
        })
    }
}

pub(super) fn bounds(
    entity: &EntitySchema,
    request: &Request<'_>,
    plan: &Plan<'_>,
) -> Result<Option<Bounds>, Error> {
    if empty_input(entity, request, plan) {
        return Ok(None);
    }
    let prefix = ScanPrefix::new(entity, request, plan);
    if prefix.bytes.len() > crate::MAX_INDEX_KEY_BYTES {
        return Ok(None);
    }
    let next = next_field(entity, plan.index, plan.fixed_components);
    let exact = next.is_none() || prefix.fixed_owner == entity.primary_key.len();
    let tail = prefix
        .owner_tail(entity)
        .map(|field| (field, prefix.bytes.clone()));
    let mut lower = Endpoint {
        key: StoreKey::new(prefix.bytes)?,
        inclusive: true,
    };
    let mut upper = if exact {
        Endpoint {
            key: lower.key.clone(),
            inclusive: true,
        }
    } else {
        Endpoint {
            key: StoreKey::new(successor(lower.key.to_vec())?)?,
            inclusive: false,
        }
    };
    for (component, base) in next
        .map(|field| (field, plan.prefix.as_slice()))
        .into_iter()
        .chain(
            tail.as_ref()
                .map(|(field, bytes)| (*field, bytes.as_slice())),
        )
    {
        // Skip the whole prefix when later fields or an owner suffix can follow it.
        let component_key = |operand: &[u8], after: bool| {
            let bytes = [base, operand].concat();
            StoreKey::new(if after { successor(bytes)? } else { bytes })
        };
        for clause in plan.clauses() {
            let (term, comparison, operand) =
                match ClauseBound::for_field(entity, component, clause, base.len())? {
                    Some(ClauseBound::Single {
                        term,
                        comparison,
                        key,
                    }) => (term, comparison, key),
                    Some(ClauseBound::Membership { low, high }) => {
                        lower.tighten(component_key(low, false)?, true, Ordering::Greater);
                        upper.tighten(
                            component_key(high, component.has_suffix)?,
                            !component.has_suffix,
                            Ordering::Less,
                        );
                        continue;
                    }
                    None => continue,
                };
            // Less-than predicates require presence too. Their upper bound alone
            // would include the optional absent component (00) before present (01).
            if term.field.optional(entity) && matches!(comparison, Comparison::Lt | Comparison::Le)
            {
                lower.tighten(component_key(&[1], false)?, true, Ordering::Greater);
            }

            match comparison {
                Comparison::Eq | Comparison::StartsWith => {
                    lower.tighten(component_key(operand, false)?, true, Ordering::Greater);
                    let prefix = component.has_suffix || comparison == Comparison::StartsWith;
                    upper.tighten(component_key(operand, prefix)?, !prefix, Ordering::Less);
                }
                Comparison::Gt => lower.tighten(
                    component_key(operand, component.has_suffix)?,
                    component.has_suffix,
                    Ordering::Greater,
                ),
                Comparison::Ge => {
                    lower.tighten(component_key(operand, false)?, true, Ordering::Greater)
                }
                Comparison::Lt => {
                    upper.tighten(component_key(operand, false)?, false, Ordering::Less)
                }
                Comparison::Le => upper.tighten(
                    component_key(operand, component.has_suffix)?,
                    !component.has_suffix,
                    Ordering::Less,
                ),
                _ => {}
            }
        }
    }
    if let Some(cursor) = request.cursor {
        let key = StoreKey::new(cursor.position.clone())?;

        // Old or caller-selected positions must never widen the predicate range.
        if plan.descending {
            upper.tighten(key, cursor.resume == super::Resume::Retry, Ordering::Less);
        } else {
            lower.tighten(
                key,
                cursor.resume == super::Resume::Retry,
                Ordering::Greater,
            );
        }
    }
    // Do not hand contradictory or equal-exclusive bounds to the supplier.
    if lower.key > upper.key || (lower.key == upper.key && !(lower.inclusive && upper.inclusive)) {
        return Ok(None);
    }

    Ok(Some((lower.into_bound(), upper.into_bound())))
}
