//! Select a proven ordered path or a bounded complete-sort fallback.

use super::{Comparison, OrderTerm, Predicate, QueryOperand, Request, SortDirection, fixed};
use crate::{EntitySchema, Error, IndexSchema, IndexValue, key, store::admit_index_prefix};

// Carry the admitted prefix and its component count together; downstream proofs
// must not reconstruct equality-prefix selection from the request independently.
pub(super) struct IndexPath<'a> {
    pub index: &'a IndexSchema,
    pub prefix: Vec<u8>,
    pub fixed: usize,
}

// Failure to encode a derived prefix disqualifies this candidate only. The
// original predicates have already been admitted and remain on the plan.
fn automatic_prefix<'a>(
    entity: &EntitySchema,
    index: &'a IndexSchema,
    values: &[IndexValue<'_>],
) -> Result<Option<IndexPath<'a>>, Error> {
    if index.present_only && values.contains(&IndexValue::Absent) {
        return Ok(None);
    }

    match admit_index_prefix(entity, index, values) {
        Ok(prefix) => Ok(Some(IndexPath {
            index,
            prefix,
            fixed: values.len(),
        })),
        Err(Error::Limit) => Ok(None),
        Err(error) => Err(error),
    }
}

#[derive(Clone, Copy)]
pub(super) struct SortField {
    pub field: super::ResolvedField,
    pub descending: bool,
}

pub(super) enum Path<'a> {
    Primary,
    Index(IndexPath<'a>, bool),
    Filtered { sort: Option<Vec<SortField>> },
}

pub(super) fn primary_descending(order: Option<&[OrderTerm<'_>]>, entity: &EntitySchema) -> bool {
    order.and_then(|terms| terms.last()).is_some_and(|term| {
        Some(&term.field) == entity.primary_key.last()
            && term.direction == SortDirection::Descending
    })
}

fn resolve_order(
    entity: &EntitySchema,
    order: Option<&[OrderTerm<'_>]>,
) -> Result<[SortField; 4], Error> {
    // Plan admission bounds the order to four fields. Indexed paths allocate no
    // additional sort metadata; materialize it only for the complete fallback.
    let mut positions = [SortField {
        field: super::ResolvedField::direct(0),
        descending: false,
    }; 4];
    if let Some(order) = order {
        if order.is_empty() {
            return Err(Error::InvalidQuery);
        }
        for (
            i,
            &OrderTerm {
                field: name,
                direction,
            },
        ) in order.iter().enumerate()
        {
            let field = super::ResolvedField::resolve(entity, name)?;
            if (field.member.is_none() && !key::supports(entity.fields[field.position].value))
                || order[..i].iter().any(|term| term.field == name)
                || (entity.primary_key == [name] && i + 1 != order.len())
            {
                return Err(Error::InvalidQuery);
            }
            positions[i] = SortField {
                field,
                descending: direction == SortDirection::Descending,
            };
        }
    }
    Ok(positions)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum OrderUse {
    Rows,
    Aggregate,
}

pub(super) fn select<'a>(
    entity: &'a EntitySchema,
    request: &Request<'_>,
    order: Option<&[OrderTerm<'_>]>,
    usage: OrderUse,
) -> Result<Path<'a>, Error> {
    // Unordered aggregates choose their filtered access path after predicate
    // admission. Only an explicit index needs order admission at this stage.
    if order.is_none() && request.index.is_none() && usage == OrderUse::Aggregate {
        return Ok(Path::Primary);
    }
    let positions = resolve_order(entity, order)?;
    let primary_fixed =
        &entity.primary_key[..fixed::prefix(entity.primary_key, entity, request).count()];
    let single_row = primary_fixed.len() == entity.primary_key.len();
    let primary_direction = primary_descending(order, entity);
    let direction = |index, fixed| {
        if single_row {
            Some(primary_direction)
        } else {
            scan_direction(
                entity,
                request,
                order.unwrap_or_default(),
                index,
                fixed,
                primary_direction,
            )
        }
    };
    if let Some((name, values)) = &request.index {
        let index = entity.index_by_name(name).ok_or(Error::InvalidQuery)?;
        if values.len() > index.fields.len() {
            return Err(Error::InvalidQuery);
        }
        let prefix = admit_index_prefix(entity, index, values)?;
        let exact_owner = usage == OrderUse::Rows && index.is_unique_lookup(values.len());
        if !complete_membership(entity, index, index.fields, values, request) {
            return Err(Error::InvalidQuery);
        }
        let descending = if order.is_none() || exact_owner {
            primary_direction
        } else {
            direction(Some(index), values.len()).ok_or(Error::InvalidQuery)?
        };
        return Ok(Path::Index(
            IndexPath {
                index,
                prefix,
                fixed: values.len(),
            },
            descending,
        ));
    }
    // No secondary prefix can narrow a direct primary-key seek. Resumed DISTINCT
    // pages may already be bound to a secondary traversal.
    if single_row && (!request.distinct || request.cursor.is_none()) {
        return Ok(Path::Primary);
    }
    // Any valid order holds for zero or one owner. A resumed query keeps the
    // physical path bound to its cursor. Aggregates select their own paths.
    if usage == OrderUse::Rows
        && request.cursor.is_none()
        && !request.predicates.is_empty()
        && let Some(path) = unique_lookup(entity, request)?
    {
        return Ok(Path::Index(path, primary_direction));
    }
    let default_primary =
        order.is_none() && (request.distinct || request.fixed_equalities(entity).next().is_none());
    if default_primary {
        return Ok(Path::Primary);
    }
    let primary_fits = direction(None, 0).is_some();
    let mut best: Option<(IndexPath<'_>, bool)> = None;
    for index in entity.indexes {
        let values = leading_equalities(entity, request, index);
        // The row tree already covers a secondary prefix fixing only the
        // same leading primary fields, without a separate owner lookup.
        if (primary_fits
            && index.filter.is_none()
            && (values.is_empty()
                || (entity.primary_key.len() > 1
                    && index.fields[..values.len()]
                        .iter()
                        .all(|name| primary_fixed.contains(name)))))
            || !complete_membership(entity, index, index.fields, &values, request)
        {
            continue;
        }
        let Some(descending) = direction(Some(index), values.len()) else {
            continue;
        };
        if best
            .as_ref()
            .is_none_or(|(old, _)| rank(index, values.len()) < rank(old.index, old.fixed))
            && let Some(path) = automatic_prefix(entity, index, &values)?
        {
            best = Some((path, descending));
        }
    }
    // A restrictive prefix avoids unrelated candidates. Otherwise prefer direct
    // primary traversal to fetching rows through an equally broad index scan.
    if let Some((path, descending)) = best {
        return Ok(Path::Index(path, descending));
    }
    if primary_fits {
        return Ok(Path::Primary);
    }

    // A live cursor or a retained input scan must advance along one physical order.
    // Only a fresh row query can fall back to a complete sort.
    if request.cursor.is_some() || usage == OrderUse::Aggregate {
        return Err(Error::InvalidQuery);
    }
    // For try_one, any second owner proves multiplicity and the sole owner
    // is independent of order. DISTINCT may still need to compare owners.
    if request.goal == super::RowGoal::Only && !request.distinct {
        return Ok(Path::Filtered { sort: None });
    }
    // Every requested field has been admitted. Equal components contribute
    // neither ordering nor tie-breaking bytes to the complete sort.
    let order = order.ok_or(Error::InvalidQuery)?;
    let mut varying = Vec::with_capacity(order.len() + 1);
    for (i, &OrderTerm { field: name, .. }) in order.iter().enumerate() {
        if fixed::value(entity, request, name).is_none() {
            varying.push(positions[i]);
        }
    }
    for name in entity.primary_key {
        let position = entity.field_position(name).ok_or(Error::InvalidSchema)?;
        if !varying
            .iter()
            .any(|order| order.field.member.is_none() && order.field.position == position)
        {
            varying.push(SortField {
                field: super::ResolvedField::direct(position),
                descending: false,
            });
        }
    }
    Ok(Path::Filtered {
        sort: Some(varying),
    })
}

/// A full unique key has at most one owner, so using it preserves primary order.
fn unique_lookup<'a>(
    entity: &'a EntitySchema,
    request: &Request<'_>,
) -> Result<Option<IndexPath<'a>>, Error> {
    for index in entity
        .indexes
        .iter()
        .filter(|i| i.unique && i.fields.len() <= request.predicates.len())
    {
        let values = leading_equalities(entity, request, index);
        if index.is_unique_lookup(values.len())
            && let Some(path) = automatic_prefix(entity, index, &values)?
        {
            return Ok(Some(path));
        }
    }

    Ok(None)
}

// Synchronous value aggregates may seek one proven owner without relying on
// selectivity estimates. Retained jobs keep the traversal bound to their cursor.
pub(super) fn select_unique_aggregate_path<'a>(
    entity: &'a EntitySchema,
    request: &Request<'_>,
    plan: &mut super::Plan<'a>,
) -> Result<(), Error> {
    if plan.index.is_none()
        && !request.predicates.is_empty()
        && fixed::prefix(entity.primary_key, entity, request).count() < entity.primary_key.len()
        && let Some(path) = unique_lookup(entity, request)?
    {
        plan.use_index(entity, path);
    }
    Ok(())
}

// Reuse ordering and predicate coverage before committing to an endpoint. Fixed-width
// required values have a single winning representation and fit the comparison budget.
pub(super) fn select_extremum_endpoint<'a>(
    entity: &'a EntitySchema,
    request: &Request<'a>,
    plan: &mut super::Plan<'a>,
    field: &crate::FieldSchema,
) -> Result<bool, Error> {
    if field.optional || key::fixed_width(field.value).is_none() || request.index.is_some() {
        return Ok(false);
    }
    let order = [OrderTerm {
        field: field.name,
        direction: SortDirection::Ascending,
    }];
    let path = select(entity, request, Some(&order), OrderUse::Aggregate);
    match path {
        Ok(Path::Primary) => Ok(page_covers_predicates(entity, request, plan)),
        Ok(Path::Index(path, _)) => {
            let covered = covers_keys(
                entity,
                request,
                plan,
                CoveragePath::Candidate(&path),
                &|field| {
                    path.index.fields[..path.fixed]
                        .contains(&field)
                        .then(|| fixed::value(entity, request, field))
                        .flatten()
                },
            );
            if covered {
                plan.use_index(entity, path);
            }
            Ok(covered)
        }
        Ok(Path::Filtered { .. }) | Err(Error::InvalidQuery) => Ok(false),
        Err(error) => Err(error),
    }
}

///
/// CandidateRank
/// Lower ranks win. Declaration order defines the planner's tie breakers.
///
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct CandidateRank<'a> {
    multiple_owners: bool,
    requires_owner_read: bool,
    fixed_components: std::cmp::Reverse<usize>,
    lacks_secondary_bound: bool,
    index_width: usize,
    index_name: &'a str,
}

pub(super) struct FilteredPath<'a> {
    // None retains the already admitted traversal, including an explicit index.
    index: Option<IndexPath<'a>>,
    pub keys_cover_predicates: bool,
}

impl<'a> FilteredPath<'a> {
    pub fn apply_index(self, entity: &EntitySchema, plan: &mut super::Plan<'a>) {
        if let Some(index) = self.index {
            plan.use_index(entity, index);
        }
    }
}

/// Select a complete input range before reduction or sorting. Predicate coverage
/// saves owner reads only when the terminal can consume keys alone.
pub(super) fn select_filtered_path<'a>(
    entity: &'a EntitySchema,
    request: &Request<'_>,
    plan: &super::Plan<'a>,
    probe: Option<super::probe::MemberProbe>,
) -> Result<FilteredPath<'a>, Error> {
    if request.index.is_some() {
        return Ok(FilteredPath {
            index: None,
            keys_cover_predicates: plan.index.is_some()
                && covers_keys(entity, request, plan, CoveragePath::Selected, &|field| {
                    fixed_prefix_value(entity, request, plan, field)
                }),
        });
    }
    let fixed = fixed::prefix(entity.primary_key, entity, request).count();
    let primary = &entity.primary_key[..fixed];
    if covers_keys(entity, request, plan, CoveragePath::Primary, &|field| {
        if primary.contains(&field) {
            fixed::value(entity, request, field)
        } else {
            None
        }
    }) {
        return Ok(FilteredPath {
            index: None,
            keys_cover_predicates: true,
        });
    }
    let exact_id = fixed == entity.primary_key.len();
    let mut best = None;
    for index in entity.indexes {
        let Some(candidate) = rank_candidate(entity, request, plan, index, probe, exact_id)? else {
            continue;
        };
        // A covered unique key proves exhaustion in one visit.
        if !candidate.rank.multiple_owners && candidate.path.keys_cover_predicates {
            return Ok(candidate.path);
        }
        if best
            .as_ref()
            .is_none_or(|old: &RankedPath| candidate.rank < old.rank)
        {
            best = Some(candidate);
        }
    }
    Ok(best.map_or(
        FilteredPath {
            index: None,
            keys_cover_predicates: false,
        },
        |winner| winner.path,
    ))
}

struct RankedPath<'a> {
    rank: CandidateRank<'a>,
    path: FilteredPath<'a>,
}

fn rank_candidate<'a>(
    entity: &'a EntitySchema,
    request: &Request<'_>,
    plan: &super::Plan<'a>,
    index: &'a IndexSchema,
    probe: Option<super::probe::MemberProbe>,
    exact_id: bool,
) -> Result<Option<RankedPath<'a>>, Error> {
    let can_probe = probe.is_some();
    let values = leading_equalities(entity, request, index);
    if !complete_membership(entity, index, index.fields, &values, request) {
        return Ok(None);
    }
    let Some(path) = automatic_prefix(entity, index, &values)? else {
        return Ok(None);
    };
    let covered = probe == Some(super::probe::MemberProbe::CountWithRows)
        && covers_keys(
            entity,
            request,
            plan,
            CoveragePath::Candidate(&path),
            &|field| fixed::prefix_value(index.fields, &values, field),
        );
    let single_owner = index.is_unique_lookup(path.fixed);
    if !covered
        && (exact_id
            || (!single_owner
                && !super::range::preserves_primary_bounds(entity, plan, &path, can_probe)))
    {
        return Ok(None);
    }
    let (fixed, width, name) = rank(index, path.fixed);
    let bounded = !(single_owner && covered)
        && super::range::has_secondary_bound(entity, plan, &path, can_probe);
    // A complete sparse traversal already skips rows with absent components.
    if values.is_empty() && !bounded && !covered && index.covers_all_rows() {
        return Ok(None);
    }
    let score = CandidateRank {
        multiple_owners: !single_owner,
        requires_owner_read: !covered,
        fixed_components: fixed,
        lacks_secondary_bound: !bounded,
        index_width: width,
        index_name: name,
    };
    Ok(Some(RankedPath {
        rank: score,
        path: FilteredPath {
            index: Some(path),
            keys_cover_predicates: covered,
        },
    }))
}

#[derive(Clone, Copy)]
enum CoveragePath<'a> {
    Selected,
    Primary,
    Candidate(&'a IndexPath<'a>),
}

// Plan admission emits one encoded term per predicate, in request order.
pub(super) fn page_covers_predicates(
    entity: &EntitySchema,
    request: &Request<'_>,
    plan: &super::Plan<'_>,
) -> bool {
    if !plan.union.is_empty() {
        // The merge constructor proved one OR clause. Other clauses require a row.
        return plan.clauses().count() == 1;
    }
    covers_keys(entity, request, plan, CoveragePath::Selected, &|field| {
        if plan.index.is_none() && entity.primary_key.contains(&field) {
            fixed::prefix(entity.primary_key, entity, request)
                .find(|(name, _)| *name == field)
                .map(|(_, value)| value)
        } else {
            fixed_prefix_value(entity, request, plan, field)
        }
    })
}

fn covers_keys<'a>(
    entity: &EntitySchema,
    request: &Request<'_>,
    plan: &super::Plan<'_>,
    path: CoveragePath<'_>,
    lookup: &dyn Fn(&str) -> Option<IndexValue<'a>>,
) -> bool {
    let (index, fixed, prefix) = match path {
        CoveragePath::Selected => (plan.index, plan.fixed_components, &plan.prefix),
        CoveragePath::Primary => (None, 0, &plan.prefix),
        CoveragePath::Candidate(path) => (Some(path.index), path.fixed, &path.prefix),
    };
    let owner = std::cell::LazyCell::new(|| {
        super::range::ScanPrefix::for_path(entity, request, index, fixed, prefix)
    });
    plan.admitted_clauses(request).all(|(clause, terms)| {
        clause_covered(
            entity,
            (index, fixed, prefix.len()),
            clause,
            terms,
            lookup,
            || &owner,
        )
    })
}

pub(super) fn clause_covered<'a, 'p>(
    entity: &EntitySchema,
    (index, fixed, prefix_len): (Option<&IndexSchema>, usize, usize),
    clause: &[Predicate<'_>],
    terms: &[super::Term<'_>],
    lookup: &dyn Fn(&str) -> Option<IndexValue<'a>>,
    owner: impl FnOnce() -> &'p super::range::ScanPrefix,
) -> bool {
    let key_proves_clause = clause.iter().zip(terms).any(|(p, term)| {
        // Every entry in an admitted sparse path has all its components.
        (term.tests_presence
            && (entity.field_is_required(p.field)
                || index.is_some_and(|i| i.present_only && i.fields.contains(&p.field))))
            || index
                .and_then(|i| i.filter)
                .is_some_and(|(flag, expected)| p.matches_flag(flag, expected))
            || fixed_comparison(entity, p, lookup) == Some(true)
    });

    key_proves_clause
        || super::range::key_range_proves_clause(entity, index, fixed, terms, prefix_len)
        || (entity.primary_key.len() > 1 && owner().tail_proves_clause(entity, terms))
}

fn leading_equalities<'a>(
    entity: &EntitySchema,
    request: &Request<'a>,
    index: &IndexSchema,
) -> Vec<IndexValue<'a>> {
    fixed::prefix(index.fields, entity, request)
        .map(|(_, value)| value)
        .collect()
}

// Prefer a longer fixed prefix, then fewer fields, then the logical index name.
fn rank(index: &IndexSchema, fixed: usize) -> (std::cmp::Reverse<usize>, usize, &str) {
    (std::cmp::Reverse(fixed), index.fields.len(), index.name)
}

// Test the predicate directly, without following field-to-field comparisons.
fn directly_requires_presence(predicate: &Predicate<'_>, name: &str) -> bool {
    if predicate.field != name {
        return false;
    }
    let other_absent = match predicate.operand {
        QueryOperand::Length(_) => false,
        QueryOperand::Literal(value) => value == IndexValue::Absent,
        QueryOperand::Field(_) => return false,
    };

    !predicate.comparison.accepts_absent(other_absent)
}

fn requires_presence<'a>(
    predicate: &Predicate<'_>,
    name: &str,
    entity: &EntitySchema,
    request: &Request<'_>,
    lookup: &dyn Fn(&str) -> Option<IndexValue<'a>>,
) -> bool {
    let Some(other) = predicate.compared_field(name) else {
        return directly_requires_presence(predicate, name);
    };

    if let Some(value) = lookup(other) {
        return !predicate
            .comparison
            .accepts_absent(value == IndexValue::Absent);
    }
    match predicate.comparison {
        Comparison::Eq => {
            entity.field_is_required(other)
                || presence_clause(entity, request, other, lookup, &|p| {
                    directly_requires_presence(p, other)
                })
        }
        Comparison::Ne => false,
        comparison => !comparison.accepts_absent(false) && !comparison.accepts_absent(true),
    }
}

// One mandatory clause must reject absence in every alternative.
pub(super) fn requires_present_field(
    entity: &EntitySchema,
    request: &Request<'_>,
    name: &str,
) -> bool {
    let lookup = |field: &str| fixed::value(entity, request, field);
    presence_clause(entity, request, name, &lookup, &|p| {
        requires_presence(p, name, entity, request, &lookup)
    })
}

// Look through one field equality only. The peer must have its own direct
// presence constraint; equalities cannot supply evidence for each other.
fn presence_clause<'a>(
    entity: &EntitySchema,
    request: &Request<'_>,
    name: &str,
    lookup: &dyn Fn(&str) -> Option<IndexValue<'a>>,
    requires: &dyn Fn(&Predicate<'_>) -> bool,
) -> bool {
    request.clauses().any(|clause| {
        let mut needs_presence = false;
        for predicate in clause {
            if requires(predicate) {
                needs_presence = true;
                continue;
            }
            // An alternative on another field can still match an absent row.
            // Discard it only when the request itself fixes a contradictory value.
            if clause.len() == 1
                || predicate.field == name
                || fixed_comparison(entity, predicate, lookup) != Some(false)
            {
                return false;
            }
        }
        needs_presence
    })
}

// Sparse traversal must cover every possible match. Each optional component needs
// a present prefix operand or a mandatory clause whose alternatives all reject
// absence on that same field. Presence alone never makes an ordering field fixed.
pub(super) fn complete_membership(
    entity: &EntitySchema,
    index: &IndexSchema,
    prefix_fields: &[&str],
    values: &[IndexValue<'_>],
    request: &Request<'_>,
) -> bool {
    if let Some((flag, expected)) = index.filter
        && !request
            .clauses()
            .any(|clause| matches!(clause, [p] if p.matches_flag(flag, expected)))
    {
        return false;
    }
    !index.present_only
        || index.fields.iter().all(|name| {
            entity.field_by_name(name).is_some_and(|field| {
                !field.optional
                    || fixed::prefix_value(prefix_fields, values, name)
                        .is_some_and(|v| v != IndexValue::Absent)
                    || requires_present_field(entity, request, name)
            })
        })
}

fn scan_direction(
    entity: &EntitySchema,
    request: &Request<'_>,
    order: &[OrderTerm<'_>],
    index: Option<&IndexSchema>,
    prefix_len: usize,
    primary_direction: bool,
) -> Option<bool> {
    // An empty requested field list leaves just the primary-key tie-breaker.
    let fields = index.map_or(&[][..], |i| i.fields);
    let fixed = |name: &&str| {
        fields[..prefix_len].contains(name) || fixed::value(entity, request, name).is_some()
    };
    // A fixed primary key admits at most one record, so every admitted order fits.
    if entity
        .primary_key
        .iter()
        .all(|name| fields[..prefix_len].contains(name))
    {
        return Some(primary_direction);
    }
    // Once the requested order distinguishes a complete unique tuple, no
    // later term can break a tie. Only varying key components set the direction.
    if index.is_some_and(|i| i.unique) && !order.is_empty() {
        let mut wanted = order.iter().filter(|term| !fixed(&term.field));
        let mut direction = None;
        let matches = fields.iter().filter(|name| !fixed(name)).all(|name| {
            let Some(OrderTerm {
                field: requested,
                direction: direction_term,
            }) = wanted.next()
            else {
                return false;
            };
            let descending = *direction_term == SortDirection::Descending;
            requested == name && *direction.get_or_insert(descending) == descending
        });
        if matches {
            return Some(direction.unwrap_or(primary_direction));
        }
    }
    // Current physical keys share one direction. Constant fields do not affect
    // ordering, but every varying field must agree with the primary tie-breaker.
    if order.iter().any(|term| {
        (term.direction == SortDirection::Descending) != primary_direction && !fixed(&term.field)
    }) {
        return None;
    }
    // The primary key uniquely determines all later components. Compare both
    // sequences only up to it, stripping fields constant across matching rows.
    if entity.primary_key.len() > 1 {
        fn normalized<'a>(
            fields: &[&'a str],
            primary: &[&'a str],
            fixed: impl Fn(&&str) -> bool,
        ) -> Vec<&'a str> {
            let mut sequence = Vec::new();
            for &name in fields.iter().chain(primary.iter()) {
                if !fixed(&name) && !sequence.contains(&name) {
                    sequence.push(name);
                }
                if primary
                    .iter()
                    .all(|key| fixed(key) || sequence.contains(key))
                {
                    break;
                }
            }
            sequence
        }
        let requested: Vec<_> = order.iter().map(|term| term.field).collect();
        return (normalized(&requested, entity.primary_key, fixed)
            == normalized(fields, entity.primary_key, fixed))
        .then_some(primary_direction);
    }
    let wanted = order
        .iter()
        .map(|term| term.field)
        .take_while(|name| *name != entity.primary_key[0])
        .filter(|name| !fixed(name))
        .chain(std::iter::once(entity.primary_key[0]));
    let supplied = fields
        .iter()
        .copied()
        .take_while(|name| *name != entity.primary_key[0])
        .filter(|name| !fixed(name))
        .chain(std::iter::once(entity.primary_key[0]));

    wanted.eq(supplied).then_some(primary_direction)
}

// The caller supplies either known query values or just the selected key prefix.
pub(super) fn fixed_comparison<'a>(
    entity: &EntitySchema,
    predicate: &Predicate<'_>,
    lookup: &dyn Fn(&str) -> Option<IndexValue<'a>>,
) -> Option<bool> {
    if let Some(result) = predicate.constant_comparison(entity) {
        return Some(result);
    }
    let left = lookup(predicate.field)?;
    let right = match predicate.operand {
        QueryOperand::Length(threshold) => {
            let length = if left == IndexValue::Absent {
                None
            } else {
                Some(u32::try_from(super::scalar_bytes(left)?.len()).ok()?)
            };

            return Some(predicate.comparison.accepts_length(length, threshold));
        }
        QueryOperand::Literal(operand) => operand,
        QueryOperand::Field(field) => lookup(field)?,
    };

    predicate.comparison.accepts_fixed_values(left, right)
}

pub(super) fn fixed_prefix_value<'a>(
    entity: &EntitySchema,
    request: &Request<'a>,
    plan: &super::Plan<'_>,
    field: &str,
) -> Option<IndexValue<'a>> {
    let index = plan.index?;
    if index.fields[..plan.fixed_components].contains(&field) {
        fixed::value(entity, request, field)
    } else {
        None
    }
}

// Only singleton clauses constrain every match. Required prefixes or suffixes
// must agree on their shared bytes. Ne alone allows absence and cannot narrow length.
fn excluded_by_bounds(
    entity: &EntitySchema,
    request: &Request<'_>,
    predicate: &Predicate<'_>,
) -> bool {
    if request.predicates.len() < 2 {
        return false;
    }
    match (predicate.comparison, predicate.operand) {
        (_, QueryOperand::Length(n)) => conflicting_length(entity, request, predicate, n),
        (op @ (Comparison::StartsWith | Comparison::EndsWith), operand) => {
            bound_bytes(entity, request, operand)
                .is_some_and(|bytes| conflicting_affix(entity, request, predicate.field, op, bytes))
        }
        _ => false,
    }
}

fn bound_bytes<'a>(
    entity: &EntitySchema,
    request: &Request<'a>,
    operand: QueryOperand<'a>,
) -> Option<&'a [u8]> {
    let value = match operand {
        QueryOperand::Literal(value) => value,
        QueryOperand::Field(name) => fixed::value(entity, request, name)?,
        QueryOperand::Length(_) => return None,
    };
    super::scalar_bytes(value)
}

fn conflicting_affix(
    entity: &EntitySchema,
    request: &Request<'_>,
    field: &str,
    op: Comparison,
    bytes: &[u8],
) -> bool {
    request
        .mandatory_predicates()
        .filter(|other| other.field == field && other.comparison == op)
        .filter_map(|other| bound_bytes(entity, request, other.operand))
        .any(|other| {
            let (long, short) = if bytes.len() >= other.len() {
                (bytes, other)
            } else {
                (other, bytes)
            };
            !op.accepts_bytes(long, short)
        })
}

fn conflicting_length(
    entity: &EntitySchema,
    request: &Request<'_>,
    predicate: &Predicate<'_>,
    threshold: u32,
) -> bool {
    let Some(field) = entity.index_field(predicate.field) else {
        return false;
    };
    let Some(mut max) = super::length_limit(field.value) else {
        return false;
    };
    let mut min = 0;
    for bound in request.mandatory_predicates() {
        if bound.field != predicate.field {
            continue;
        }
        let (comparison, n) = match (bound.comparison, bound.operand) {
            (comparison, QueryOperand::Length(n)) => (comparison, n),
            // Collection lengths count elements, even for a Text or Blob needle.
            (Comparison::Contains, _) if super::member_type(field.value).is_some() => {
                (Comparison::Ge, 1)
            }
            (Comparison::StartsWith | Comparison::EndsWith | Comparison::Contains, operand) => {
                let Some(bytes) = bound_bytes(entity, request, operand) else {
                    continue;
                };
                (
                    Comparison::Ge,
                    u32::try_from(bytes.len()).unwrap_or(u32::MAX),
                )
            }
            _ => continue,
        };
        match comparison {
            Comparison::Eq => {
                min = min.max(n);
                max = max.min(n);
            }
            Comparison::Ge => min = min.max(n),
            Comparison::Le => max = max.min(n),
            Comparison::Gt => {
                let Some(lower) = n.checked_add(1) else {
                    return true;
                };
                min = min.max(lower);
            }
            Comparison::Lt => {
                let Some(upper) = n.checked_sub(1) else {
                    return true;
                };
                max = max.min(upper);
            }
            _ => continue,
        }
        if min > max
            || predicate
                .comparison
                .uniform_length_result(min, max, threshold)
                == Some(false)
        {
            return true;
        }
    }
    false
}

// A mandatory clause is impossible only if every alternative is disproved.
pub(super) fn has_conflicting_predicates(
    entity: &EntitySchema,
    request: &Request<'_>,
    index: Option<&IndexSchema>,
) -> bool {
    if request.index.is_none()
        && (request.predicates.len() < 2 || request.fixed_equalities(entity).next().is_none())
    {
        return request.clauses().any(|clause| {
            clause.iter().all(|p| {
                p.constant_comparison(entity) == Some(false)
                    || excluded_by_bounds(entity, request, p)
            })
        });
    }
    let prefix = request.index.as_ref().zip(index);
    let components = prefix
        .into_iter()
        .flat_map(|((_, values), index)| index.fields.iter().copied().zip(values.iter().copied()));
    if components
        .chain(request.fixed_equalities(entity))
        .any(|(field, value)| {
            value == IndexValue::Absent && requires_present_field(entity, request, field)
        })
    {
        return true;
    }
    let lookup = |field: &str| fixed::value(entity, request, field);

    request.clauses().any(|clause| {
        clause.iter().all(|p| {
            fixed_comparison(entity, p, &lookup) == Some(false)
                || excluded_by_bounds(entity, request, p)
        })
    })
}
