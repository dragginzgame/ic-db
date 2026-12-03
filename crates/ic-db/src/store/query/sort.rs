//! Complete bounded sorting; no prefix answers, cursor state or generic sorter.

use super::{
    MAX_COMPARISON_KEY, Plan, QueryPage, Request, admit_output, copy_projection, projection_size,
    retain_row_bytes,
};
use crate::codec::FieldSpan;
use crate::{EntitySchema, Error, IndexValue};

pub(super) struct Collection<'a> {
    rows: Vec<Row>,
    state_bytes: usize,
    request: &'a Request<'a>,
    prefix_len: Option<usize>,
}

struct Row {
    key: Box<[u8]>,
    bytes: Vec<u8>,
}

impl<'a> Collection<'a> {
    pub(super) fn new(request: &'a Request<'a>, strategy: super::distinct::Strategy) -> Self {
        Self {
            rows: Vec::new(),
            state_bytes: 0,
            request,
            prefix_len: match strategy {
                super::distinct::Strategy::Sorted { prefix_len } => Some(prefix_len),
                _ => None,
            },
        }
    }

    pub(super) fn push(
        &mut self,
        entity: &EntitySchema,
        plan: &Plan<'_>,
        values: &[IndexValue<'_>],
        bytes: &[u8],
        spans: &[FieldSpan],
        key: &mut Vec<u8>,
    ) -> Result<(), Error> {
        if self.prefix_len.is_none() {
            self.request.goal.check_result_count(self.rows.len() + 1)?;
        }
        key.clear();
        let order = plan.sort.as_ref().ok_or(Error::InvalidQuery)?;
        // Trailing fields only order representatives of the same projected
        // value. Its leading components suffice for both ranking and equality.
        for term in order.iter().take(self.prefix_len.unwrap_or(order.len())) {
            let start = key.len();
            term.field
                .with_value(entity, bytes, values, spans, |value, optional| {
                    value.append_component(optional, key)
                })?;
            if key.len() > MAX_COMPARISON_KEY {
                return Err(Error::Limit);
            }
            // Components are prefix-free (including text terminators and absence).
            // Complementing one component reverses it without changing later ties.
            if term.descending {
                for byte in &mut key[start..] {
                    *byte = !*byte;
                }
            }
        }
        // The projected tuple decides the order between distinct results. Once
        // evicted, a tuple ranks below every retained tuple, even if seen again
        // with a different primary tie-breaker.
        let compare = |row: &Row| {
            if self.request.descending {
                key.as_slice().cmp(&row.key)
            } else {
                row.key.as_ref().cmp(key.as_slice())
            }
        };
        let full = self.rows.len() == self.request.rows;
        let candidates = if full {
            let (worst, better) = self.rows.split_last().ok_or(Error::InvalidQuery)?;
            match compare(worst) {
                std::cmp::Ordering::Equal => return Ok(()),
                std::cmp::Ordering::Less if self.request.goal == super::RowGoal::Page => {
                    return Err(Error::TooManyRows);
                }
                std::cmp::Ordering::Less => return Ok(()),
                std::cmp::Ordering::Greater => better,
            }
        } else {
            self.rows.as_slice()
        };
        let position = match candidates.binary_search_by(compare) {
            Ok(_) => return Ok(()),
            Err(_) if full && self.request.goal == super::RowGoal::Page => {
                return Err(Error::TooManyRows);
            }
            Err(position) => position,
        };
        if self.prefix_len.is_some() {
            self.request.goal.check_result_count(self.rows.len() + 1)?;
        }
        if self.rows.len() == self.request.rows {
            // Release the worst retained output before charging its replacement.
            let removed = self.rows.pop().ok_or(Error::InvalidQuery)?;
            self.state_bytes -= removed.key.len() + removed.bytes.capacity();
            drop(removed);
        }
        let size = plan
            .row_output
            .mask()
            .map_or(bytes.len(), |mask| projection_size(spans, mask));
        let row = retain_row_bytes(&mut self.state_bytes, key.len(), size, || {
            plan.row_output.mask().map_or_else(
                || bytes.to_vec(),
                |mask| copy_projection(bytes, spans, mask, size),
            )
        })?;
        self.rows.insert(
            position,
            Row {
                key: Box::from(key.as_slice()),
                bytes: row,
            },
        );

        Ok(())
    }

    // Only called after the scanner observes exhaustion. Retained keys are unique.
    pub(super) fn finish(
        &mut self,
        byte_limit: usize,
        page: &mut QueryPage<Vec<u8>>,
    ) -> Result<(), Error> {
        for row in self.rows.drain(..) {
            admit_output(row.bytes.len(), byte_limit, &mut page.output_bytes)?;
            page.rows.push(row.bytes);
        }

        Ok(())
    }
}
