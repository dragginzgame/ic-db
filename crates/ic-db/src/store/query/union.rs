//! Ordered merge of nonunique equality prefixes with identical primary-key suffixes.
use super::{Comparison, Map, Plan, Request, TermOperand, range};
use crate::store_key::StoreKey;
use crate::{EntitySchema, Error, key};
use ic_storage::{Memory, adapter::MapIter};
use std::ops::Bound;

pub(super) struct Prefix {
    #[cfg(feature = "explain")]
    pub index: &'static str,
    bytes: Vec<u8>,
}

pub(super) fn prefixes(
    entity: &EntitySchema,
    request: &Request<'_>,
    plan: &Plan<'_>,
) -> Option<Vec<Prefix>> {
    if request.predicates.len() < 2 {
        return None;
    }
    let [order] = request.order.as_deref()? else {
        return None;
    };
    if entity.primary_key != [order.field]
        || request.distinct
        || request.index.is_some()
        || plan.path().index.is_some()
        || plan.sort.is_some()
        || request.work < 2
    {
        return None;
    }
    let max_owner_bytes = match entity.fields[plan.primary].value {
        crate::FieldType::Subaccount => 33,
        field => key::fixed_width(field)?,
    };
    let clause = plan.clauses().find(|c| c.len() >= 2)?;
    let mut prefixes = Vec::<Prefix>::new();
    for term in clause {
        let TermOperand::Literal {
            bytes: component, ..
        } = &term.operand
        else {
            return None;
        };
        if term.comparison != Comparison::Eq || term.field.member.is_some() {
            return None;
        }
        let field = &entity.fields[term.field.position];
        let index = entity
            .indexes
            .iter()
            .find(|idx| !idx.unique && idx.covers_all_rows() && idx.fields == [field.name])?;
        let mut bytes = super::super::index_prefix(entity.id, index.id);
        bytes.extend_from_slice(component);
        if bytes.len() + max_owner_bytes > crate::MAX_INDEX_KEY_BYTES {
            return None;
        }
        if !prefixes.iter().any(|p| p.bytes == bytes) {
            prefixes.push(Prefix {
                #[cfg(feature = "explain")]
                index: index.name,
                bytes,
            });
        }
    }
    // Each matching branch costs a candidate even when several identify the same row.
    (prefixes.len() >= 2 && prefixes.len() <= request.work).then_some(prefixes)
}

struct Branch<'a, M: Memory> {
    iter: MapIter<'a, StoreKey, Vec<u8>, M>,
    head: Option<(StoreKey, Vec<u8>)>,
    prefix_len: usize,
}
impl<M: Memory> Branch<'_, M> {
    fn advance(&mut self, descending: bool) {
        self.head = if descending {
            self.iter.next_back()
        } else {
            self.iter.next()
        }
        .map(|entry| entry.into_pair());
    }

    fn suffix(&self) -> Option<&[u8]> {
        self.head.as_ref().map(|(key, _)| &key[self.prefix_len..])
    }
}

pub(super) struct Merge<'a, M: Memory> {
    branches: Vec<Branch<'a, M>>,
    descending: bool,
}

impl<'a, M: Memory> Merge<'a, M> {
    pub fn new(map: &'a Map<M>, plan: &Plan<'_>, bounds: &range::Bounds) -> Result<Self, Error> {
        let mut branches = Vec::new();
        for prefix in &plan.union {
            let translate = |bound: &Bound<StoreKey>| -> Result<Bound<StoreKey>, Error> {
                let project = |key: &StoreKey| {
                    if let Some(suffix) = key.strip_prefix(plan.path().prefix) {
                        StoreKey::new([prefix.bytes.as_slice(), suffix].concat())
                    } else {
                        // The exclusive upper bound immediately beyond this entity.
                        StoreKey::new(range::successor(prefix.bytes.clone())?)
                    }
                };
                Ok(match bound {
                    Bound::Included(key) => Bound::Included(project(key)?),
                    Bound::Excluded(key) => Bound::Excluded(project(key)?),
                    Bound::Unbounded => return Err(Error::InvalidQuery),
                })
            };
            let mut branch = Branch {
                iter: map.range((translate(&bounds.0)?, translate(&bounds.1)?)),
                head: None,
                prefix_len: prefix.bytes.len(),
            };
            branch.advance(plan.descending);
            branches.push(branch);
        }
        Ok(Self {
            branches,
            descending: plan.descending,
        })
    }

    // Copy only the selected owner and drain every matching branch. The executor
    // validates each physical entry against that owner before emitting one row.
    pub fn next(
        &mut self,
        entity: u32,
        keys: &mut Vec<StoreKey>,
    ) -> Result<Option<(StoreKey, Vec<u8>)>, Error> {
        let best = self
            .branches
            .iter()
            .filter_map(Branch::suffix)
            .min_by(|a, b| if self.descending { b.cmp(a) } else { a.cmp(b) });
        let Some(owner) = best.map(<[u8]>::to_vec) else {
            return Ok(None);
        };
        for branch in &mut self.branches {
            if branch.suffix() == Some(owner.as_slice()) {
                let (key, value) = branch.head.take().ok_or(Error::Corrupt)?;
                if value != owner {
                    return Err(Error::Corrupt);
                }
                keys.push(key);
                branch.advance(self.descending);
            }
        }
        Ok(Some((
            StoreKey::new(super::super::prefix(super::super::ROW_TAG, entity, &owner))?,
            owner,
        )))
    }
}
