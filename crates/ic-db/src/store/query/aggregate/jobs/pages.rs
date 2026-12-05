//! Bounded pages over immutable completed groups; no additional durable state.

use super::{
    super::{Completed, GroupOrder, Groups, admit_output},
    JobHandle, JobOutcome,
    storage::Record,
};
use crate::Error;

/// One page of completed retained groups. Keep `next` when mapping `rows`.
#[derive(Debug)]
pub struct GroupPage<T> {
    /// Completed groups in the bound query's selected total order.
    pub rows: Vec<T>,
    /// None marks the end of the selected result, including the query's total limit.
    pub next: Option<GroupCursor>,
}

/// Logical position in one completed retained job, not an authorization token.
/// Positions are revalidated against the selected result; caller edits can skip
/// rows intentionally but cannot change the result or advance input progress.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupCursor {
    handle: JobHandle,
    position: u8,
}
impl GroupCursor {
    const PREFIX: &[u8; 3] = b"GP1";

    /// Encode a fixed 30-byte transport cursor.
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(Self::PREFIX.len() + JobHandle::ENCODED_LEN + 1);
        bytes.extend_from_slice(Self::PREFIX);
        self.handle.append_to(&mut bytes);
        bytes.push(self.position);

        bytes
    }

    /// Decode bounded framing; resume also checks the live job and result bounds.
    /// # Errors
    /// Refuses unsupported versions, malformed handles or zero positions. Resume checks the position against the completed result.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, Error> {
        let Some((position, handle)) = bytes
            .strip_prefix(Self::PREFIX)
            .and_then(|tail| tail.split_last())
        else {
            return Err(Error::InvalidCursor);
        };
        if *position == 0 {
            return Err(Error::InvalidCursor);
        }

        Ok(Self {
            handle: JobHandle::from_bytes(handle).map_err(|_| Error::InvalidCursor)?,
            position: *position,
        })
    }
}

#[derive(Clone, Copy)]
pub(super) struct PageRequest<'a> {
    pub size: usize,
    pub after: Option<&'a GroupCursor>,
}

pub(super) fn admit(
    page: Option<PageRequest<'_>>,
    handle: &JobHandle,
    record: &Record,
) -> Result<(), Error> {
    if let Some(cursor) = page.and_then(|page| page.after)
        && (cursor.handle != *handle
            || !matches!(
                record.meta.phase,
                JobOutcome::Complete(()) | JobOutcome::Expired
            ))
    {
        return Err(Error::InvalidCursor);
    }

    Ok(())
}

pub(super) fn group_page<T>(
    groups: Groups,
    limit: usize,
    bytes: usize,
    page: Option<PageRequest<'_>>,
    handle: &JobHandle,
    decode: fn(&[u8], Completed) -> Result<T, Error>,
) -> Result<(GroupPage<T>, usize), Error> {
    if groups.initial.is_none() {
        let keys = groups.rows.values().map(|(key, _)| key.as_slice());
        let decode_key = |key: &[u8]| decode(key, Completed::Key);
        return match groups.selection.order {
            GroupOrder::FirstOccurrence => {
                let ordered = groups.first_occurrences()?;
                select_keys(ordered.iter().copied(), bytes, page, handle, decode_key)
            }
            GroupOrder::KeyDescending => select_keys(keys.rev(), bytes, page, handle, decode_key),
            _ => select_keys(keys, bytes, page, handle, decode_key),
        };
    }
    // Finalize every measure before selection; even an excluded overflow must refuse.
    let rows = groups.into_output(limit)?;
    let sizes = rows
        .iter()
        .map(|(key, value)| key.len() + value.encoded_len());
    let window = select(sizes, bytes, page, handle)?;
    window.decode(rows.into_iter(), |(key, value)| decode(&key, value))
}

fn select_keys<'a, T>(
    keys: impl ExactSizeIterator<Item = &'a [u8]> + Clone,
    bytes: usize,
    page: Option<PageRequest<'_>>,
    handle: &JobHandle,
    decode: impl FnMut(&'a [u8]) -> Result<T, Error>,
) -> Result<(GroupPage<T>, usize), Error> {
    let window = select(keys.clone().map(<[u8]>::len), bytes, page, handle)?;
    window.decode(keys, decode)
}

struct PageWindow {
    range: std::ops::Range<usize>,
    next: Option<GroupCursor>,
    used: usize,
}

impl PageWindow {
    fn decode<R, T>(
        self,
        rows: impl Iterator<Item = R>,
        decode: impl FnMut(R) -> Result<T, Error>,
    ) -> Result<(GroupPage<T>, usize), Error> {
        let rows = rows
            .skip(self.range.start)
            .take(self.range.len())
            .map(decode)
            .collect::<Result<_, _>>()?;
        Ok((
            GroupPage {
                rows,
                next: self.next,
            },
            self.used,
        ))
    }
}

// Admit the entire page's byte budget before invoking any caller-supplied value decoder.
fn select(
    sizes: impl ExactSizeIterator<Item = usize>,
    bytes: usize,
    page: Option<PageRequest<'_>>,
    handle: &JobHandle,
) -> Result<PageWindow, Error> {
    let start = page
        .and_then(|page| page.after)
        .map_or(0, |cursor| usize::from(cursor.position));
    let total = sizes.len();
    if start > total {
        return Err(Error::InvalidCursor);
    }
    let capacity = page.map_or(total, |page| page.size);
    let mut end = start;
    let mut used = 0;
    for size in sizes.skip(start).take(capacity) {
        match admit_output(size, bytes, &mut used) {
            Ok(()) => end += 1,
            // The cursor stays before the uncharged row so the next page retries it.
            Err(Error::Limit | Error::RowTooLarge) if page.is_some() && end > start => break,
            Err(error) => return Err(error),
        }
    }
    let next = (end < total).then(|| GroupCursor {
        handle: handle.clone(),
        position: end as u8,
    });
    Ok(PageWindow {
        range: start..end,
        next,
        used,
    })
}
