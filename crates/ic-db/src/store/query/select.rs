//! Typed column selection at the boundary of the shared projection executor.

use super::{Decoder, Entity, Error, Memory, Query, QueryPage, RowGoal, TopRows, fetch_rows};
use super::{Projection, decode_record};
use crate::{Value, codec::FieldSpan};
use std::marker::PhantomData;

/// A column of entity `E` whose stored value decodes to `T`.
pub struct Column<E, T> {
    position: u8,
    decode: fn(&mut Decoder<'_>) -> Result<T, Error>,
    entity: PhantomData<fn(E)>,
}

impl<E, T> Copy for Column<E, T> {}
impl<E, T> Clone for Column<E, T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<E, T> Column<E, T> {
    #[doc(hidden)]
    pub const fn new(position: u8, decode: fn(&mut Decoder<'_>) -> Result<T, Error>) -> Self {
        Self {
            position,
            decode,
            entity: PhantomData,
        }
    }
    fn read_span(&self, bytes: &[u8], spans: &[FieldSpan]) -> Result<T, Error> {
        let span = spans[usize::from(self.position)];
        super::decode_exact(span.slice(bytes), self.decode)
    }
}

/// Field handles supplied to a selection by an authored entity.
pub trait SelectColumns: Entity {
    /// The generated fields, with their exact stored Rust types.
    type Columns;
    #[doc(hidden)]
    const COLUMNS: Self::Columns;
}

mod sealed {
    pub trait Sealed {}

    pub trait PageShape<E: super::Entity> {
        type Output;
        fn fetch<M: super::Memory>(
            &self,
            query: super::Query<'_, E, M>,
        ) -> Result<super::QueryPage<Self::Output>, super::Error>;
        #[cfg(feature = "explain")]
        fn explain<'a, M: super::Memory>(
            &self,
            query: &super::Query<'a, E, M>,
        ) -> Result<super::super::explain::QueryPlan<'a>, super::Error>;
    }
}

/// A single selected column or a tuple of two to four columns from one entity.
pub trait Selection<E>: sealed::Sealed {
    /// The value returned for each matching row.
    type Output;
    #[doc(hidden)]
    fn decode_spans(&self, bytes: &[u8], spans: &[FieldSpan]) -> Result<Self::Output, Error>;
    #[doc(hidden)]
    fn positions(&self) -> impl AsRef<[u8]>;
    #[doc(hidden)]
    fn decode(&self, reader: &mut Decoder<'_>, order: &[usize]) -> Result<Self::Output, Error>;
}

impl<E, T> sealed::Sealed for Column<E, T> {}
impl<E, T> Selection<E> for Column<E, T> {
    type Output = T;
    fn decode_spans(&self, bytes: &[u8], spans: &[FieldSpan]) -> Result<T, Error> {
        self.read_span(bytes, spans)
    }
    fn positions(&self) -> impl AsRef<[u8]> {
        [self.position]
    }
    fn decode(&self, reader: &mut Decoder<'_>, _: &[usize]) -> Result<T, Error> {
        (self.decode)(reader)
    }
}

// Projected bytes are in durable field order. Decode each field once in that
// order, then assemble the tuple in the caller's order.
macro_rules! tuple_selection {
    ($( $index:tt $ty:ident $slot:ident ),+) => {
        impl<E, $($ty),+> sealed::Sealed for ($(Column<E, $ty>,)+) {}
        impl<E, $($ty),+> Selection<E> for ($(Column<E, $ty>,)+) {
            type Output = ($($ty,)+);
            fn decode_spans(&self, bytes: &[u8], spans: &[FieldSpan]) -> Result<Self::Output, Error> {
                Ok(($(self.$index.read_span(bytes, spans)?,)+))
            }
            fn positions(&self) -> impl AsRef<[u8]> { [$(self.$index.position),+] }
            fn decode(&self, reader: &mut Decoder<'_>, order: &[usize]) -> Result<Self::Output, Error> {
                $(let mut $slot = None;)+
                for &index in order {
                    match index {
                        $($index => $slot = Some((self.$index.decode)(reader)?),)+
                        _ => return Err(Error::Corrupt),
                    }
                }
                Ok(($($slot.ok_or(Error::Corrupt)?,)+))
            }
        }
    };
}
tuple_selection!(0 A a, 1 B b);
tuple_selection!(0 A a, 1 B b, 2 C c);
tuple_selection!(0 A a, 1 B b, 2 C c, 3 D d);

/// Named record result selected by `select_as`.
pub struct NamedRecord<R>(PhantomData<R>);

impl<'a, E: Entity, M: Memory> Query<'a, E, M> {
    /// Select a named record whose field names and definitions match the entity.
    #[must_use]
    pub fn select_as<R: Value>(self) -> SelectedQuery<'a, E, M, NamedRecord<R>> {
        SelectedQuery {
            query: self,
            selection: NamedRecord(PhantomData),
        }
    }
}

impl<E: Entity, R: Value> sealed::PageShape<E> for NamedRecord<R> {
    type Output = R;
    fn fetch<M: Memory>(&self, query: Query<'_, E, M>) -> Result<QueryPage<R>, Error> {
        fetch_rows(
            &query.db,
            E::SCHEMA,
            query.request,
            Some(Projection::Record(R::definition())),
        )?
        .page
        .decode_rows(decode_record)
    }

    #[cfg(feature = "explain")]
    fn explain<'a, M: Memory>(
        &self,
        query: &Query<'a, E, M>,
    ) -> Result<super::explain::QueryPlan<'a>, Error> {
        query.explain_page(Some(Projection::Record(R::definition())))
    }
}

/// A bounded query with its result columns selected.
pub struct SelectedQuery<'a, E, M: Memory, S> {
    query: Query<'a, E, M>,
    selection: S,
}

impl<'a, E: SelectColumns, M: Memory> Query<'a, E, M> {
    /// Select a field or tuple before fetching, e.g. `.select(|e| (e.id, e.name))`.
    /// The selector runs once and receives field handles. Apply filters, order and cursor first.
    #[must_use]
    pub fn select<S: Selection<E>>(
        self,
        fields: impl FnOnce(E::Columns) -> S,
    ) -> SelectedQuery<'a, E, M, S> {
        SelectedQuery {
            query: self,
            selection: fields(E::COLUMNS),
        }
    }
}

impl<'a, E: Entity, M: Memory, S: sealed::PageShape<E>> SelectedQuery<'a, E, M, S> {
    /// Explain the selected page, including its projection and cursor admission.
    /// # Errors
    /// Returns the same planning errors as [`Self::fetch`].
    #[cfg(feature = "explain")]
    pub fn explain(&self) -> Result<super::explain::QueryPlan<'a>, Error> {
        self.selection.explain(&self.query)
    }

    /// Fetch the selected values with ordinary query bounds and continuation.
    /// # Errors
    /// Repeated columns refuse. Ordinary query, projection and cursor errors apply.
    pub fn fetch(self) -> Result<QueryPage<S::Output>, Error> {
        observe!(query, { self.selection.fetch(self.query) })
    }

    /// Return the first 1..=32 winners in query order, including an in-memory sort when needed.
    /// # Errors
    /// Refuses a cursor or invalid count. Inconclusive work or byte exhaustion returns an error.
    pub fn top(self, n: usize) -> Result<TopRows<S::Output>, Error> {
        self.query
            .top_page(n, |query| self.selection.fetch(query))
            .map(QueryPage::into_top)
    }

    /// Collect the complete column projection within the row, work and encoded-byte budgets.
    /// # Errors
    /// Returns the same errors as the unprojected complete collection and column selection.
    pub fn collect_bounded(self, max_rows: usize) -> Result<Vec<S::Output>, Error> {
        self.query
            .terminal_page(RowGoal::Complete(max_rows), |query| {
                self.selection.fetch(query)
            })
            .map(|page| page.rows)
    }

    /// Return the first selected value in query order.
    /// # Errors
    /// Returns `Limit` if the work budget ends before a match or proven exhaustion.
    /// Ordinary selection and query errors apply.
    pub fn first(self) -> Result<Option<S::Output>, Error> {
        self.query
            .terminal_page(RowGoal::First, |query| self.selection.fetch(query))
            .map(|mut page| page.rows.pop())
    }

    /// Return the sole selected result, or `None` on a proven miss.
    /// # Errors
    /// A second match returns `MultipleMatches`; an inconclusive scan returns
    /// `Limit`. A continuation is refused. Ordinary selection and query errors apply.
    pub fn try_one(self) -> Result<Option<S::Output>, Error> {
        self.query
            .terminal_page(RowGoal::Only, |query| self.selection.fetch(query))
            .map(|mut page| page.rows.pop())
    }
}

impl<E: Entity, M: Memory, T> SelectedQuery<'_, E, M, Column<E, T>> {
    /// Return the minimum present value of this column, or None on empty/all-absent input.
    /// # Errors
    /// Uses the work, order and operand rules of [`Query::min`].
    pub fn min(self) -> Result<super::Aggregate<Option<T>>, Error> {
        self.extremum(super::aggregate::Extremum::Min)
    }

    /// Return the maximum present value of this column, or None on empty/all-absent input.
    /// # Errors
    /// Uses the work, order and operand rules of [`Query::max`].
    pub fn max(self) -> Result<super::Aggregate<Option<T>>, Error> {
        self.extremum(super::aggregate::Extremum::Max)
    }

    fn extremum(
        self,
        kind: super::aggregate::Extremum,
    ) -> Result<super::Aggregate<Option<T>>, Error> {
        observe!(query, {
            self.query
                .column_extremum(self.selection.position, kind, |bytes| {
                    super::decode_exact(bytes, self.selection.decode)
                })
        })
    }
}

impl<E: Entity, S: Selection<E>> sealed::PageShape<E> for S {
    type Output = S::Output;
    #[cfg(feature = "explain")]
    fn explain<'a, M: Memory>(
        &self,
        query: &Query<'a, E, M>,
    ) -> Result<super::explain::QueryPlan<'a>, Error> {
        let positions = self.positions();
        query.explain_page(Some(super::Projection::Columns(positions.as_ref())))
    }

    fn fetch<M: Memory>(&self, query: Query<'_, E, M>) -> Result<QueryPage<S::Output>, Error> {
        let selection = self;
        let positions = selection.positions();
        let positions = positions.as_ref();
        let raw = fetch_rows(
            &query.db,
            E::SCHEMA,
            query.request,
            Some(super::Projection::Columns(positions)),
        )?
        .page;
        let mut slots = [0, 1, 2, 3];
        let order = &mut slots[..positions.len()];
        order.sort_unstable_by_key(|&index| positions[index]);
        raw.decode_rows(|bytes| {
            super::decode_exact(bytes, |reader| selection.decode(reader, order))
        })
    }
}
