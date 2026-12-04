//! Bounded fluent traversal. Typed result construction stays outside shared execution.

mod aggregate;
mod browse;
pub use browse::{BrowseEntity, BrowseFrom, BrowsePage, BrowseValue};
mod cursor;
use crate::codec::FieldSpan;
pub use cursor::QueryCursor;
use cursor::Resume;
mod distinct;
mod fixed;
mod get_many;
pub use get_many::{GetMany, SelectedGetMany};
#[cfg(feature = "explain")]
pub mod explain;
mod order;
mod predicate;
mod probe;
mod range;
mod select;
mod sort;
mod union;
use crate::member::ResolvedField;
use crate::store_key::StoreKey;
pub use select::{Column, NamedRecord, SelectColumns, SelectedQuery, Selection};

pub use aggregate::{
    Aggregate, CountPage, GroupCount, GroupOrder, GroupSummaries, GroupSummary, GroupSummaryPage,
    GroupValue, SummaryMeasure,
    jobs::{
        AggregateJobs, GroupCursor, GroupPage, JobHandle, JobOutcome, JobStep, RetainedCount,
        RetainedGroups, RetainedValue,
    },
};

use super::{
    Database, ENTITY_PREFIX_BYTES, INDEX_PREFIX_BYTES, Map, prefix, read_index_owner,
    validate_index_entry,
};
use crate::{
    Entity, EntitySchema, Error, FieldType, IndexSchema, IndexValue, TypeBody, TypeSchema, Value,
    codec::Decoder, key, named_schema::TypeGraph, primary::PrimaryKey,
};
use ic_storage::Memory;
use std::{
    cell::{Ref, RefCell},
    marker::PhantomData,
    ops::Deref,
    rc::Rc,
};

const MAX_TERMS: usize = 8;
const MAX_WORK: usize = 512;
const MAX_OUTPUT: usize = 128 * 1024;
const MAX_COMPARISON_KEY: usize = 4096;
const MAX_DISTINCT_VALUES: usize = 32;
const MAX_STATE_BYTES: usize = 128 * 1024;

/// Direction of one field in an explicit result order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortDirection {
    /// Smaller values first; absence precedes present values.
    Ascending,
    /// Larger values first; absence follows present values.
    Descending,
}

/// An explicit sort field. A bare field name defaults to ascending order.
#[derive(Clone, Copy)]
pub struct OrderTerm<'a> {
    field: &'a str,
    direction: SortDirection,
}

impl<'a, T: AsRef<str> + ?Sized> From<&'a T> for OrderTerm<'a> {
    fn from(field: &'a T) -> Self {
        Self {
            field: field.as_ref(),
            direction: SortDirection::Ascending,
        }
    }
}

impl<'a, T: AsRef<str> + ?Sized> From<(&'a T, SortDirection)> for OrderTerm<'a> {
    fn from((field, direction): (&'a T, SortDirection)) -> Self {
        Self {
            field: field.as_ref(),
            direction,
        }
    }
}

/// Exact comparison. Equality distinguishes absent values; ranges and pattern matches require presence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Comparison {
    /// Equal, including two absent values.
    Eq = 0,
    /// Not equal, including absent versus present.
    Ne = 1,
    /// Present and less than the present operand.
    Lt = 2,
    /// Present and less than or equal to the present operand.
    Le = 3,
    /// Present and greater than the present operand.
    Gt = 4,
    /// Present and greater than or equal to the present operand.
    Ge = 5,
    /// Present Text or Blob starts with an exact operand of the same type.
    /// Text uses UTF-8 bytes without normalization; Blob uses raw bytes.
    /// Empty prefixes match all present values, including empty values; other types refuse.
    StartsWith = 6,
    /// Present Text or Blob ends with an exact operand of the same type.
    /// Empty suffixes match all present values; text is not normalized.
    EndsWith = 7,
    /// A present list or set contains an equal scalar member, or a present Text
    /// or Blob contains the exact byte sequence of the same type.
    /// Empty substring needles match every present Text/Blob. Text uses UTF-8 without normalization.
    Contains = 8,
}

impl Comparison {
    fn supports_record_member(self) -> bool {
        self.is_relational() || matches!(self, Self::StartsWith | Self::EndsWith)
    }

    fn is_relational(self) -> bool {
        matches!(
            self,
            Self::Eq | Self::Ne | Self::Lt | Self::Le | Self::Gt | Self::Ge
        )
    }

    fn supports_scalar(self, field: FieldType) -> bool {
        self.is_relational()
            || matches!(
                key::operand_type(field),
                FieldType::Text { .. } | FieldType::Blob { .. }
            )
    }

    fn admit(self, field: FieldType, optional: bool, value: IndexValue<'_>) -> Result<(), Error> {
        value.admit(field, optional)?;
        if !self.supports_scalar(field) {
            return Err(Error::InvalidQuery);
        }
        if value == IndexValue::Absent && !matches!(self, Self::Eq | Self::Ne) {
            return Err(Error::InvalidOperand);
        }

        Ok(())
    }

    fn accepts(self, actual: Option<&[u8]>, operand: Option<&[u8]>, optional: bool) -> bool {
        let (Some(actual), Some(operand)) = (actual, operand) else {
            return self.accepts_absent(actual.is_none() == operand.is_none());
        };

        match self {
            Self::Eq => actual == operand,
            Self::Ne => actual != operand,
            Self::StartsWith | Self::EndsWith | Self::Contains => {
                // Compare escaped content, never the presence byte or terminator.
                // In particular, optional empty text must not match suffix U+0001.
                fn content(key: &[u8], optional: bool) -> Option<&[u8]> {
                    crate::key::bytes_prefix(key.get(usize::from(optional)..)?)
                }

                content(actual, optional)
                    .zip(content(operand, optional))
                    .is_some_and(|(actual, operand)| match self {
                        // Prefixes start at a component boundary: escaping each
                        // byte preserves prefix identity for Text and Blob alike.
                        Self::StartsWith => actual.starts_with(operand),
                        // A suffix starting after 00 starts inside an escaped zero
                        // (00 FF), not at a raw-byte boundary. This matters for Blob
                        // operands beginning FF; valid UTF-8 cannot begin there.
                        Self::EndsWith => actual
                            .strip_suffix(operand)
                            .is_some_and(|prefix| prefix.last() != Some(&0)),
                        _ => contains_component(actual, operand),
                    })
            }
            Self::Lt => actual < operand,
            Self::Le => actual <= operand,
            Self::Gt => actual > operand,
            Self::Ge => actual >= operand,
        }
    }

    // Compare admitted operands directly whenever their typed order is available.
    fn accepts_values(self, left: IndexValue<'_>, right: IndexValue<'_>) -> Option<bool> {
        match self {
            Self::Eq => Some(equal_values(left, right)),
            Self::Ne => Some(!equal_values(left, right)),
            _ => match left.integer_cmp(&right) {
                Some(order) => self.accepts_order(order),
                None => Some(self.accepts_bytes(scalar_bytes(left)?, scalar_bytes(right)?)),
            },
        }
    }

    // Planning compares admitted literals with the same absence and key order as traversal.
    fn accepts_fixed_values(self, left: IndexValue<'_>, right: IndexValue<'_>) -> Option<bool> {
        if left == IndexValue::Absent || right == IndexValue::Absent {
            return Some(self.accepts_absent(left == right));
        }
        if let Some(result) = self.accepts_values(left, right) {
            return Some(result);
        }
        if !self.is_relational() {
            return None;
        }
        // Other admitted scalars use the declared component order.
        let mut encoded = Vec::new();
        left.append_component(false, &mut encoded);
        let split = encoded.len();
        right.append_component(false, &mut encoded);
        let (left, right) = encoded.split_at(split);
        Some(self.accepts(Some(left), Some(right), false))
    }

    // Text and Blob operands borrowed from rows or fixed query values are already unframed.
    fn accepts_bytes(self, actual: &[u8], operand: &[u8]) -> bool {
        match self {
            Self::StartsWith => actual.starts_with(operand),
            Self::EndsWith => actual.ends_with(operand),
            Self::Contains => memchr::memmem::find(actual, operand).is_some(),
            _ => self.accepts(Some(actual), Some(operand), false),
        }
    }

    fn accepts_order(self, order: std::cmp::Ordering) -> Option<bool> {
        Some(match self {
            Self::Eq => order.is_eq(),
            Self::Ne => !order.is_eq(),
            Self::Lt => order.is_lt(),
            Self::Le => order.is_le(),
            Self::Gt => order.is_gt(),
            Self::Ge => order.is_ge(),
            _ => return None,
        })
    }

    fn accepts_length(self, actual: Option<u32>, threshold: u32) -> bool {
        actual.map_or_else(
            || self.accepts_absent(false),
            |n| self.accepts_order(n.cmp(&threshold)) == Some(true),
        )
    }

    // These byte-length predicates admit exactly one present scalar value.
    fn empty_length_value(self, threshold: u32, field: FieldType) -> Option<IndexValue<'static>> {
        if !matches!((self, threshold), (Self::Eq | Self::Le, 0) | (Self::Lt, 1)) {
            return None;
        }
        match key::operand_type(field) {
            FieldType::Text { .. } => Some(IndexValue::Text("")),
            FieldType::Blob { .. } => Some(IndexValue::Blob(&[])),
            _ => None,
        }
    }

    // A result is uniform only when every integer in the inclusive interval agrees.
    fn uniform_length_result(self, min: u32, max: u32, n: u32) -> Option<bool> {
        match self {
            Self::Eq | Self::Ne if min == max || n < min || n > max => {
                Some(self.accepts_length(Some(min), n))
            }
            Self::Lt | Self::Ge if max < n || min >= n => Some(self.accepts_length(Some(min), n)),
            Self::Le | Self::Gt if max <= n || min > n => Some(self.accepts_length(Some(min), n)),
            _ => None,
        }
    }

    // One side is absent. Equality/inequality are symmetric; execution,
    // presence-only filters and sparse membership share this rule.
    fn accepts_absent(self, other_absent: bool) -> bool {
        match self {
            Self::Eq => other_absent,
            Self::Ne => !other_absent,
            _ => false,
        }
    }
}

// Both slices are validated component contents with presence/terminator removed.
fn contains_component(actual: &[u8], needle: &[u8]) -> bool {
    let Some(start) = memchr::memmem::find(actual, needle) else {
        return false;
    };
    if start == 0 || actual[start - 1] != 0 {
        return true;
    }
    // Only a Blob needle starting FF can match inside an escaped zero (00 FF).
    // A valid overlapping match may follow. One raw search avoids repeatedly
    // scanning long prefixes. Each temporary is bounded by the row byte limit.
    fn raw(content: &[u8]) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(content.len().min(crate::codec::MAX_ROW_BYTES));
        let mut encoded = content.iter();
        while let Some(&byte) = encoded.next() {
            bytes.push(byte);
            if byte == 0 {
                encoded.next();
            }
        }

        bytes
    }

    memchr::memmem::find(&raw(actual), &raw(needle)).is_some()
}

/// A bounded page. Empty rows do not mean completion when `next` is present.
/// Ordinary queries are live; maintenance source pages read frozen input.
#[derive(Debug)]
pub struct QueryPage<T> {
    /// Matching results in the selected total order.
    pub rows: Vec<T>,
    /// Resume position; only None establishes completion.
    pub next: Option<QueryCursor>,
    /// Examined primary/index candidates, including residual nonmatches and retries.
    pub examined: usize,
    /// Rows fetched; tracked separately from index candidates.
    pub fetched: usize,
    /// Sum of returned encoded entity/projected-record bytes, excluding transport overhead.
    pub output_bytes: usize,
}

/// Bounded winners and the cost of establishing their rank.
#[derive(Debug)]
pub struct TopRows<T> {
    /// Up to the requested number of rows in query order.
    pub rows: Vec<T>,
    /// Primary or index candidates examined.
    pub examined: usize,
    /// Owner rows read.
    pub fetched: usize,
    /// Encoded result bytes.
    pub output_bytes: usize,
}

impl<T> QueryPage<T> {
    fn into_top(self) -> TopRows<T> {
        TopRows {
            rows: self.rows,
            examined: self.examined,
            fetched: self.fetched,
            output_bytes: self.output_bytes,
        }
    }
}

impl QueryPage<Vec<u8>> {
    #[inline(never)]
    pub(super) fn decode_rows<R>(
        self,
        decode: impl Fn(&[u8]) -> Result<R, Error>,
    ) -> Result<QueryPage<R>, Error> {
        Ok(QueryPage {
            rows: self
                .rows
                .iter()
                .map(|bytes| decode(bytes))
                .collect::<Result<_, _>>()?,
            next: self.next,
            examined: self.examined,
            fetched: self.fetched,
            output_bytes: self.output_bytes,
        })
    }
}

fn decode_exact<R>(
    bytes: &[u8],
    decode: impl FnOnce(&mut Decoder<'_>) -> Result<R, Error>,
) -> Result<R, Error> {
    let mut reader = Decoder::new(bytes)?;
    let value = decode(&mut reader)?;
    reader.finish()?;
    Ok(value)
}

fn decode_record<R: Value>(bytes: &[u8]) -> Result<R, Error> {
    decode_exact(bytes, R::decode_from)
}

/// A literal, row field or length threshold in a fluent predicate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QueryOperand<'a> {
    /// Compare with this exact typed value.
    Literal(IndexValue<'a>),
    /// Compare the field's byte length (Text/Blob) or item count (list/set/map).
    Length(u32),
    /// Compare with another field or supported direct record member on the same row.
    Field(&'a str),
}

impl<'a, T: Into<IndexValue<'a>>> From<T> for QueryOperand<'a> {
    fn from(value: T) -> Self {
        Self::Literal(value.into())
    }
}

struct Predicate<'a> {
    field: &'a str,
    comparison: Comparison,
    operand: QueryOperand<'a>,
    // Consecutive alternatives form one clause; clauses are ANDed.
    or_next: bool,
}

impl<'a> Predicate<'a> {
    fn matches_flag(&self, field: &str, expected: bool) -> bool {
        self.field == field
            && self.comparison == Comparison::Eq
            && matches!(self.operand, QueryOperand::Literal(IndexValue::Bool(actual)) if actual == expected)
    }

    // The opposite operand of a field-to-field comparison, in either spelling.
    fn compared_field(&self, name: &str) -> Option<&'a str> {
        let QueryOperand::Field(right) = self.operand else {
            return None;
        };
        if self.field == name {
            Some(right)
        } else if right == name {
            Some(self.field)
        } else {
            None
        }
    }

    // Endpoints of admitted present scalar values. Text and Blob have an empty minimum.
    fn at_extreme(&self, entity: &EntitySchema, value: IndexValue<'_>, upper: bool) -> bool {
        use crate::{Date, Duration, Timestamp, Ulid};

        match value {
            IndexValue::Bool(b) => b == upper,
            IndexValue::Date(d) => d == if upper { Date::MAX } else { Date::MIN },
            IndexValue::Timestamp(t) => {
                t == if upper {
                    Timestamp::MAX
                } else {
                    Timestamp::MIN
                }
            }
            IndexValue::Duration(d) => d == if upper { Duration::MAX } else { Duration::MIN },
            IndexValue::Ulid(id) => id == if upper { Ulid::MAX } else { Ulid::MIN },
            IndexValue::UnitEnum { ordinal, .. } => entity
                .index_field(self.field)
                .is_some_and(|field| key::is_fixed_extreme(field.value, &[ordinal], upper)),
            IndexValue::Text("") | IndexValue::Blob([]) => !upper,
            _ => value.is_integer_extreme(upper),
        }
    }

    // The only field value that can satisfy this predicate, when known.
    fn fixed_equality(&self, entity: &EntitySchema) -> Option<(&'a str, IndexValue<'a>)> {
        if let QueryOperand::Length(n) = self.operand {
            let empty = self
                .comparison
                .empty_length_value(n, entity.index_field(self.field)?.value)?;
            return Some((self.field, empty));
        }
        let QueryOperand::Literal(value) = self.operand else {
            return None;
        };
        // Ordered comparisons exclude absence, including on optional fields.
        let fixed = match (self.comparison, value) {
            (Comparison::Eq, _) => value,
            (Comparison::Ne, IndexValue::Bool(excluded))
                if entity.field_is_required(self.field) =>
            {
                IndexValue::Bool(!excluded)
            }
            (cmp @ (Comparison::Ge | Comparison::Le), _)
                if self.at_extreme(entity, value, cmp == Comparison::Ge) =>
            {
                value
            }
            (Comparison::Gt, IndexValue::Bool(false)) => IndexValue::Bool(true),
            (Comparison::Lt, IndexValue::Bool(true)) => IndexValue::Bool(false),
            _ => return None,
        };
        Some((self.field, fixed))
    }

    // Each of these predicates matches exactly the rows where the field is present.
    fn tests_presence(&self, entity: &EntitySchema, operand: &TermOperand) -> bool {
        match (self.comparison, self.operand) {
            (Comparison::Ne, QueryOperand::Literal(IndexValue::Absent)) => true,
            (cmp @ (Comparison::Le | Comparison::Ge), QueryOperand::Literal(value)) => {
                self.at_extreme(entity, value, cmp == Comparison::Le)
            }
            (_, QueryOperand::Length(_)) => {
                self.present_length_result(entity) == Some(true)
                    && self.comparison != Comparison::Ne
            }
            (
                Comparison::Le
                | Comparison::Ge
                | Comparison::StartsWith
                | Comparison::EndsWith
                | Comparison::Contains,
                QueryOperand::Field(right),
            ) => right == self.field,
            (
                Comparison::StartsWith | Comparison::EndsWith | Comparison::Contains,
                QueryOperand::Literal(needle),
            ) => {
                // An empty Text/Blob collection member still requires a matching element.
                !matches!(operand, TermOperand::Member { .. })
                    && scalar_bytes(needle).is_some_and(<[u8]>::is_empty)
            }
            _ => false,
        }
    }

    // Result for every present length in the declared inclusive range, if uniform.
    fn present_length_result(&self, entity: &EntitySchema) -> Option<bool> {
        let QueryOperand::Length(n) = self.operand else {
            return None;
        };
        let max = length_limit(entity.index_field(self.field)?.value)?;
        self.comparison.uniform_length_result(0, max, n)
    }

    fn constant_comparison(&self, entity: &EntitySchema) -> Option<bool> {
        if let QueryOperand::Literal(value) = self.operand {
            // Absence also fails these comparisons at the edges of the present domain.
            return match (self.comparison, value) {
                (cmp @ (Comparison::Lt | Comparison::Gt), value)
                    if self.at_extreme(entity, value, cmp == Comparison::Gt) =>
                {
                    Some(false)
                }
                _ => None,
            };
        }
        if matches!(self.operand, QueryOperand::Length(_)) {
            let result = self.present_length_result(entity)?;
            return (result == self.comparison.accepts_absent(false)
                || entity.field_is_required(self.field))
            .then_some(result);
        }
        if !matches!(self.operand, QueryOperand::Field(right) if right == self.field) {
            return None;
        }
        match self.comparison {
            Comparison::Eq => Some(true),
            Comparison::Ne | Comparison::Lt | Comparison::Gt => Some(false),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RowGoal {
    Page,
    Top,
    First,
    Only,
    Complete(usize),
}

impl RowGoal {
    fn row_budget(self, requested: usize) -> Result<usize, Error> {
        if !(1..=super::MAX_PAGE_ROWS).contains(&requested) {
            return Err(Error::Limit);
        }
        match self {
            Self::Page | Self::Top => Ok(requested),
            Self::First => Ok(1),
            Self::Only => Ok(2),
            // Keep one extra sorted winner to prove overflow.
            Self::Complete(max) if max <= MAX_WORK => Ok(max + 1),
            Self::Complete(_) => Err(Error::Limit),
        }
    }

    fn filled_ordered_result(self, rows: usize, budget: usize) -> bool {
        matches!(self, Self::First | Self::Top) && rows == budget
    }

    // Check a proven result before charging its bytes to the response.
    fn check_result_count(self, count: usize) -> Result<(), Error> {
        match self {
            Self::Complete(max) if count > max => Err(Error::TooManyRows),
            Self::Only if count > 1 => Err(Error::MultipleMatches),
            _ => Ok(()),
        }
    }
}

struct Request<'a> {
    groups: aggregate::GroupRequest<'a>,
    predicates: Vec<Predicate<'a>>,
    index: Option<(&'a str, Vec<IndexValue<'a>>)>,
    order: Option<Vec<OrderTerm<'a>>>,
    descending: bool,
    distinct: bool,
    goal: RowGoal,
    rows: usize,
    work: usize,
    bytes: usize,
    cursor: Option<&'a QueryCursor>,
    over_limit: bool,
}

impl Default for Request<'_> {
    fn default() -> Self {
        Self {
            groups: aggregate::GroupRequest::default(),
            predicates: Vec::new(),
            index: None,
            order: None,
            descending: false,
            distinct: false,
            goal: RowGoal::Page,
            rows: super::MAX_PAGE_ROWS,
            work: 128,
            bytes: MAX_OUTPUT,
            cursor: None,
            over_limit: false,
        }
    }
}

// Request construction depends on operand shapes, not the entity's Rust type.
// Keep allocation and clause loops out of every typed builder instantiation.
impl<'a> Request<'a> {
    fn within_limits(&self) -> bool {
        !self.over_limit
            && (matches!(self.goal, RowGoal::Complete(_))
                || (1..=super::MAX_PAGE_ROWS).contains(&self.rows))
            && (1..=MAX_WORK).contains(&self.work)
            && (1..=MAX_OUTPUT).contains(&self.bytes)
    }

    fn mandatory_predicates(&self) -> impl Iterator<Item = &Predicate<'a>> {
        self.clauses().filter_map(|clause| match clause {
            [term] => Some(term),
            _ => None,
        })
    }

    fn clauses(&self) -> impl Iterator<Item = &[Predicate<'a>]> {
        clauses(&self.predicates, |p| p.or_next)
    }

    #[inline(never)]
    fn filter(&mut self, field: &'a str, comparison: Comparison, operand: QueryOperand<'a>) {
        if self.predicates.len() == MAX_TERMS {
            self.over_limit = true;
        } else {
            self.predicates.push(Predicate {
                field,
                comparison,
                operand,
                or_next: false,
            });
        }
    }

    #[inline(never)]
    fn or_clause(
        &mut self,
        alternatives: impl ExactSizeIterator<Item = (&'a str, Comparison, QueryOperand<'a>)>,
    ) {
        append_clause(
            &mut self.predicates,
            &mut self.over_limit,
            alternatives,
            |(field, comparison, operand), or_next| Predicate {
                field,
                comparison,
                operand,
                or_next,
            },
        );
    }

    #[inline(never)]
    fn filter_not_in(
        &mut self,
        field: &'a str,
        values: impl ExactSizeIterator<Item = IndexValue<'a>>,
    ) {
        if values.len() == 0 || values.len() > MAX_TERMS - self.predicates.len() {
            self.over_limit = true;

            return;
        }
        for value in values {
            self.filter(field, Comparison::Ne, QueryOperand::Literal(value));
        }
    }

    #[inline(never)]
    fn using_index(&mut self, name: &'a str, values: &[IndexValue<'a>]) {
        if values.len() > 4 {
            self.over_limit = true;
        } else {
            self.index = Some((name, values.to_vec()));
        }
    }

    #[inline(never)]
    fn order_by<T: Copy + Into<OrderTerm<'a>>>(&mut self, fields: &[T]) {
        if fields.len() > 4 {
            self.over_limit = true;

            return;
        }
        self.order = Some(fields.iter().copied().map(Into::into).collect());
    }

    fn append_order(&mut self, field: &'a str, direction: SortDirection) {
        let fields = self.order.get_or_insert_with(Vec::new);
        if fields.len() == 4 {
            self.over_limit = true;

            return;
        }
        fields.push(OrderTerm { field, direction });
    }
}

fn or_clause_mask(links: impl Iterator<Item = bool>) -> u8 {
    links
        .enumerate()
        .fold(0, |mask, (i, linked)| mask | (u8::from(linked) << i))
}

fn append_clause<I, T>(
    predicates: &mut Vec<T>,
    over_limit: &mut bool,
    terms: impl ExactSizeIterator<Item = I>,
    predicate: impl Fn(I, bool) -> T,
) {
    let count = terms.len();
    if count == 0 || count > MAX_TERMS - predicates.len() {
        *over_limit = true;
        return;
    }
    predicates.extend(
        terms
            .enumerate()
            .map(|(i, term)| predicate(term, i + 1 < count)),
    );
}

// Maintenance gets only bounded primary traversal, not a second query frontend.
pub(super) fn source_page<M: Memory>(
    map: &Map<M>,
    entity: &EntitySchema,
    binding: [u8; 32],
    incarnation: [u8; 16],
    cursor: Option<&QueryCursor>,
    rows: usize,
    bytes: usize,
) -> Result<QueryPage<Vec<u8>>, Error> {
    let request = Request {
        rows,
        work: rows,
        bytes,
        cursor,
        ..Request::default()
    };
    let plan = Plan::admit(
        entity,
        &request,
        binding,
        incarnation,
        None,
        PlanOutput::Rows,
    )?;

    execute(map, entity, &request, &plan, ScanTask::Rows)
}

pub(crate) enum QuerySource<'a, M: Memory> {
    Direct(&'a Database<M>),
    Session(Rc<RefCell<Database<M>>>),
}

enum QueryRead<'a, M: Memory> {
    Direct(&'a Database<M>),
    Session(Ref<'a, Database<M>>),
}

impl<M: Memory> Deref for QueryRead<'_, M> {
    type Target = Database<M>;

    fn deref(&self) -> &Self::Target {
        match self {
            Self::Direct(db) => db,
            Self::Session(db) => db,
        }
    }
}

impl<M: Memory> QuerySource<'_, M> {
    fn read(&self) -> Result<QueryRead<'_, M>, Error> {
        match self {
            Self::Direct(db) => Ok(QueryRead::Direct(db)),
            Self::Session(db) => db
                .try_borrow()
                .map(QueryRead::Session)
                .map_err(|_| Error::BorrowConflict),
        }
    }
}

/// Fluent exact predicates over one entity. No callback executor is generated.
/// Ordering uses primary order, an explicit index, a proven automatic path or
/// bounded complete sorting. Work exhaustion never returns a sorted prefix.
pub struct Query<'a, E, M: Memory> {
    db: QuerySource<'a, M>,
    request: Request<'a>,
    entity: PhantomData<E>,
    schema: &'static EntitySchema,
}
impl<M: Memory> Database<M> {
    /// Begin a live primary-key-ordered query. Admission occurs on `fetch`.
    #[must_use]
    pub fn query<E: Entity>(&self) -> Query<'_, E, M> {
        Query::new(QuerySource::Direct(self))
    }
}
impl<'a, E: Entity, M: Memory> Query<'a, E, M> {
    // Carry the descriptor into page execution so entities with matching row
    // layouts can share the same compiled fetch path.
    #[inline(never)]
    pub(crate) fn new(db: QuerySource<'a, M>) -> Self {
        Self {
            db,
            request: Request::default(),
            entity: PhantomData,
            schema: E::SCHEMA,
        }
    }

    /// Remove duplicate output records. Proven leading index tuples use live
    /// pages. Projecting the primary key or the varying fields of a unique key covering every match
    /// needs no duplicate tracking. Other projections scan to
    /// completion in one call, retaining at most 32 tuples within 128 KiB.
    /// That fallback preserves first-match traversal order, refuses cursors and
    /// returns `Limit` if work, result count or combined bytes cannot fit; it
    /// never returns a partial result. An individually oversized row returns
    /// `RowTooLarge`. Comparison keys are bounded to 4096 bytes.
    /// For enumeration across calls, [`RetainedQuery::distinct`] jobs
    /// retain up to 255 tuples within a 16 KiB job frame, then page the completed result.
    /// For `top(n)`, sorted DISTINCT retains the best `n` distinct tuples. Its order
    /// must lead with all varying projected fields. A mandatory literal equality
    /// fixes a field. Remove duplicates before applying `limit` and output bytes.
    #[must_use]
    pub fn distinct(mut self) -> Self {
        self.request.distinct = true;

        self
    }

    /// Add an AND term. A top-level list or set supports exact scalar membership with `Contains`.
    /// A direct scalar record member selected by [`crate::field_path!`] accepts
    /// Eq, Ne, Lt, Le, Gt and Ge against a literal. Text and Blob members
    /// also accept `StartsWith` and `EndsWith` with an operand of the same type.
    /// Eq/Ne with `IndexValue::Absent` also accept any optional stored field,
    /// including blobs and containers. Empty values are present, not absent.
    /// All operands are admitted before storage reads, including contradictory terms.
    /// On a primary traversal, mandatory Eq/Lt/Le/Gt/Ge primary-key comparisons
    /// narrow the scanned range. On an index path, those comparisons can narrow
    /// its first field after the admitted fixed prefix. Only examined rows
    /// undergo integrity checks; oversized derived bounds remain residual filters.
    /// Indexed StartsWith can seek that field's exact encoded Text/Blob prefix too.
    #[must_use]
    #[inline(never)]
    pub fn filter(
        mut self,
        field: &'a str,
        comparison: Comparison,
        value: impl Into<IndexValue<'a>>,
    ) -> Self {
        self.request
            .filter(field, comparison, QueryOperand::Literal(value.into()));

        self
    }

    /// Restrict this query to the entity's primary key. Accepts a raw key or its entity-typed ID.
    #[must_use]
    pub fn by_id(self, id: impl Into<crate::Id<E>>) -> Self {
        let key = id.into().key().into_row_key();
        E::SCHEMA
            .primary_key
            .iter()
            .zip(key.components())
            .fold(self, |query, (&field, part)| {
                query.eq(field, part.index_value())
            })
    }

    /// Require an exact field value. Equivalent to `filter(field, Comparison::Eq, value)`.
    #[must_use]
    pub fn eq(self, field: &'a str, value: impl Into<IndexValue<'a>>) -> Self {
        self.filter(field, Comparison::Eq, value)
    }

    /// Apply equality when the caller supplies a filter value. `None` adds no predicate.
    /// To select rows whose stored field is absent, use [`Self::filter_absent`].
    #[must_use]
    pub fn eq_if_some(self, field: &'a str, value: Option<impl Into<IndexValue<'a>>>) -> Self {
        match value {
            Some(value) => self.eq(field, value),
            None => self,
        }
    }

    /// Require a different value, including absent versus present.
    #[must_use]
    pub fn ne(self, field: &'a str, value: impl Into<IndexValue<'a>>) -> Self {
        self.filter(field, Comparison::Ne, value)
    }

    /// Require a present field strictly below the supplied value.
    #[must_use]
    pub fn lt(self, field: &'a str, value: impl Into<IndexValue<'a>>) -> Self {
        self.filter(field, Comparison::Lt, value)
    }

    /// Require a present field at or below the supplied value.
    #[must_use]
    pub fn lte(self, field: &'a str, value: impl Into<IndexValue<'a>>) -> Self {
        self.filter(field, Comparison::Le, value)
    }

    /// Require a present field strictly above the supplied value.
    #[must_use]
    pub fn gt(self, field: &'a str, value: impl Into<IndexValue<'a>>) -> Self {
        self.filter(field, Comparison::Gt, value)
    }

    /// Require a present field at or above the supplied value.
    #[must_use]
    pub fn gte(self, field: &'a str, value: impl Into<IndexValue<'a>>) -> Self {
        self.filter(field, Comparison::Ge, value)
    }

    /// Compare fields on the same row. Eq, Ne, Lt, Le, Gt and Ge also accept
    /// direct scalar record members on either side, as do StartsWith and EndsWith for Text and Blob.
    /// Top-level lists and sets support Contains
    /// with a present scalar field or direct record member of the element type. Text and Blob also
    /// support StartsWith, EndsWith and Contains with a present right-hand field.
    /// Types must match; Text and Blob bounds may differ within their respective families.
    /// Two absent values are equal. An ordered comparison requires two present values.
    #[must_use]
    pub fn filter_fields(mut self, left: &'a str, comparison: Comparison, right: &'a str) -> Self {
        self.request
            .filter(left, comparison, QueryOperand::Field(right));

        self
    }

    /// Compare UTF-8 bytes for Text, raw bytes for Blob, or the item count for a
    /// list, set or map. A direct Text or Blob record member also supports byte
    /// length through [`crate::field_path!`]. Accepts Eq, Ne, Lt, Le, Gt and Ge. An absent field
    /// matches Ne only; use Gt(0) for a present, nonempty value.
    #[must_use]
    pub fn filter_length(mut self, field: &'a str, comparison: Comparison, length: u32) -> Self {
        self.request
            .filter(field, comparison, QueryOperand::Length(length));

        self
    }

    /// Match rows whose optional field has a value, including an empty value.
    /// Required and unknown fields return `InvalidQuery` at admission.
    #[must_use]
    pub fn filter_present(self, field: &'a str) -> Self {
        self.filter(field, Comparison::Ne, IndexValue::Absent)
    }

    /// Match rows whose optional field has no value.
    /// Required and unknown fields return `InvalidQuery` at admission.
    #[must_use]
    pub fn filter_absent(self, field: &'a str) -> Self {
        self.filter(field, Comparison::Eq, IndexValue::Absent)
    }

    /// Match a present field within a Rust half-open range, including the start and excluding the end.
    /// Uses the same two predicate terms and cursor identity as `gte(field, start).lt(field, end)`.
    /// Empty and reversed ranges match no rows. Both bounds undergo ordinary operand admission.
    #[must_use]
    pub fn filter_range<T: Into<IndexValue<'a>>>(
        self,
        field: &'a str,
        range: std::ops::Range<T>,
    ) -> Self {
        self.gte(field, range.start).lt(field, range.end)
    }

    /// Match present ULIDs whose embedded timestamp lies in the half-open time range.
    /// Uses two ordinary key comparisons, including for empty or out-of-domain ranges.
    /// The embedded time can differ from the row's managed creation time.
    #[must_use]
    pub fn filter_ulid_time(
        self,
        field: &'a str,
        range: std::ops::Range<crate::Timestamp>,
    ) -> Self {
        let (first, last) =
            crate::Ulid::time_bounds(range).unwrap_or((crate::Ulid::MAX, crate::Ulid::MIN));
        self.filter_between(field, first, last)
    }

    /// Match a present field inside an inclusive range, ANDed with other filters.
    /// Equivalent to `filter(field, Comparison::Ge, lower)` followed by
    /// `filter(field, Comparison::Le, upper)`, including cursor/job identity.
    /// Both exact operands are admitted and consume two of the eight comparisons.
    /// Absent operands refuse; absent fields never match. Reversed bounds produce
    /// no matches, without skipping admission of either operand or other filters.
    #[must_use]
    pub fn filter_between(
        self,
        field: &'a str,
        lower: impl Into<IndexValue<'a>>,
        upper: impl Into<IndexValue<'a>>,
    ) -> Self {
        self.filter(field, Comparison::Ge, lower)
            .filter(field, Comparison::Le, upper)
    }

    /// Match a present field strictly outside an inclusive range.
    /// Equivalent to one `filter_any` clause containing `Lt lower` then `Gt upper`,
    /// including cursor/job identity. Both exact operands consume filter terms.
    /// Absent operands refuse and absent fields never match; this is not a general
    /// negation of `filter_between`. Equal bounds exclude that value; reversed
    /// bounds match every present value, once. Uses the existing single traversal
    /// and work budget, without seeking separate ranges for the two alternatives.
    #[must_use]
    pub fn filter_not_between(
        self,
        field: &'a str,
        lower: impl Into<IndexValue<'a>>,
        upper: impl Into<IndexValue<'a>>,
    ) -> Self {
        self.filter_any(&[
            (field, Comparison::Lt, lower.into()),
            (field, Comparison::Gt, upper.into()),
        ])
    }

    /// Add one OR clause, ANDed with other filters. Pass raw values of one type,
    /// `IndexValue` for mixed literal types, or `QueryOperand` to include field and length comparisons.
    /// Alternatives may compare different direct scalar members of a record.
    /// Each clause must contain at least one comparison; all filters together
    /// may contain at most eight. Empty/oversized clauses refuse with `Error::Limit`
    /// at execution. Every operand is admitted, even if another alternative matches.
    /// Matching rows occur once. With explicit scalar primary-key order, eligible literal
    /// equalities can merge separate index ranges. A one-term clause behaves like `filter`.
    #[must_use]
    pub fn filter_any<T: Copy + Into<QueryOperand<'a>>>(
        mut self,
        alternatives: &[(&'a str, Comparison, T)],
    ) -> Self {
        self.request.or_clause(
            alternatives
                .iter()
                .map(|&(field, op, value)| (field, op, value.into())),
        );
        self
    }

    /// Match a field against any supplied exact value, ANDed with other filters.
    /// Equivalent to `filter_any` with equality comparisons in the supplied order.
    /// Include `None` in a slice of optional values to match an absent field.
    /// When the field is the next traversal key component, seek between the smallest
    /// and largest member, including all tied owners. Interior candidates still consume work.
    /// Repeated members never repeat rows, but each counts toward the shared
    /// eight-comparison limit. Empty or oversized lists refuse with `Error::Limit`.
    /// Every member is admitted before reading; there is no coercion, sorting or
    /// deduplication of operands. Reordering members changes cursor/job identity.
    #[must_use]
    pub fn filter_in(
        mut self,
        field: &'a str,
        values: &[impl Copy + Into<IndexValue<'a>>],
    ) -> Self {
        self.request.or_clause(
            values
                .iter()
                .copied()
                .map(|value| (field, Comparison::Eq, QueryOperand::Literal(value.into()))),
        );

        self
    }

    /// Exclude every supplied exact value, ANDed with other filters.
    /// Equivalent to consecutive `filter(field, Comparison::Ne, value)` calls
    /// in the supplied order. Absent fields match unless absence is explicitly
    /// excluded. Empty lists refuse; all members, including duplicates, count
    /// toward the shared eight-comparison budget. Every operand is admitted.
    /// The equivalent inequality chain shares cursor/job identity; reordering
    /// the list changes that identity. No coercion or deduplication is performed.
    #[must_use]
    pub fn filter_not_in(
        mut self,
        field: &'a str,
        values: &[impl Copy + Into<IndexValue<'a>>],
    ) -> Self {
        self.request
            .filter_not_in(field, values.iter().copied().map(Into::into));

        self
    }

    /// Select index order and exact leading components (at most four).
    /// All rows matching this prefix are considered. Sparse indexes require
    /// every optional indexed component to be proven present by the prefix or
    /// filters. Every alternative in a proving OR clause must reject absence.
    #[must_use]
    pub fn using_index(mut self, name: &'a str, values: &[IndexValue<'a>]) -> Self {
        self.request.using_index(name, values);

        self
    }

    /// Append an ascending sort field. Earlier fields take precedence.
    /// The same field, work and continuation rules as [`Self::order_by`] apply.
    #[must_use]
    pub fn order_asc(mut self, field: &'a str) -> Self {
        self.request.append_order(field, SortDirection::Ascending);

        self
    }

    /// Append a descending sort field. An implicit primary-key tie-breaker
    /// stays ascending; append the primary key explicitly to choose its direction.
    #[must_use]
    pub fn order_desc(mut self, field: &'a str) -> Self {
        self.request.append_order(field, SortDirection::Descending);

        self
    }

    /// Replace the current order with 1..=4 distinct ordered scalar fields, then the primary key.
    /// A direct record member can be selected with [`crate::field_path!`].
    /// An explicitly listed primary key must be last. Bare names sort ascending. Pass (field, SortDirection) pairs for mixed directions.
    /// An empty slice needs an element type, e.g. `&[] as &[&str]`, and refuses at execution.
    /// `reverse_order` reverses the entire order. Prefer a complete ordered path.
    /// An in-memory sort uses up to 128 KiB of key/output buffers. With `fetch`,
    /// the complete result must fit one page. With `top(n)`, retain the best `n`
    /// results after duplicate removal. Work exhaustion refuses; no
    /// cursor is supported by this fallback. DISTINCT requires an identity result
    /// or an order led by all varying projected fields. Equality terms may fix
    /// leading index components. With `using_index`, require that path's order.
    #[must_use]
    #[inline(never)]
    pub fn order_by(mut self, fields: &[impl Copy + Into<OrderTerm<'a>>]) -> Self {
        self.request.order_by(fields);

        self
    }

    /// Reverse the complete result order, including its unique tie-breaker. Two reversals cancel.
    #[must_use]
    pub fn reverse_order(mut self) -> Self {
        self.request.descending = !self.request.descending;

        self
    }

    /// Return at most 1..=32 matching rows in this page.
    /// Complete-collection DISTINCT refuses if the full result exceeds this cap.
    /// A complete sort that proves an extra result returns `TooManyRows`.
    /// To request a ranked subset, call [`Self::top`].
    /// For grouped aggregates, cap the complete selected result instead; use
    /// `page` on the retained operation to set a retained grouped response's page size separately.
    #[must_use]
    // Share the by-value builder step across repeated typed call sites.
    #[inline(never)]
    pub fn limit(mut self, rows: usize) -> Self {
        self.request.rows = rows;

        self
    }

    /// Examine at most 1..=512 candidates, independently of the returned row limit.
    #[must_use]
    pub fn work_limit(mut self, candidates: usize) -> Self {
        self.request.work = candidates;

        self
    }

    /// Exercise output exhaustion with a small response in qualification fixtures.
    #[cfg(feature = "test-support")]
    #[doc(hidden)]
    #[must_use]
    pub fn test_output_limit(mut self, bytes: usize) -> Self {
        self.request.bytes = bytes;

        self
    }

    /// Continue from a borrowed cursor or pass `None` for the first page.
    /// Page resource limits may change between calls.
    #[must_use]
    pub fn after(mut self, cursor: impl Into<Option<&'a QueryCursor>>) -> Self {
        self.request.cursor = cursor.into();

        self
    }

    /// Admit and execute one page, then decode only its matching output rows.
    /// # Errors
    /// Refuses unsupported shapes, inexact operands, limits, invalid cursors and corruption.
    /// A selected output row larger than the whole byte allowance returns `RowTooLarge`.
    /// An in-memory sort with more results than the page can hold
    /// returns `TooManyRows`. Use an indexed order to paginate or [`Self::top`] for ranked winners.
    /// # Panics
    /// Supplier corruption traps without repair, as for direct record reads.
    pub fn fetch(self) -> Result<QueryPage<E>, Error> {
        observe!(query, { self.entity_page() })
    }

    /// Return the first 1..=32 winners in query order, including an in-memory sort when needed.
    /// # Errors
    /// Refuses a cursor or invalid count. Inconclusive work or byte exhaustion returns an error.
    pub fn top(self, n: usize) -> Result<TopRows<E>, Error> {
        self.top_page(n, Self::entity_page).map(QueryPage::into_top)
    }

    /// Fetch a page of typed primary keys. Covered scans trust the physical index
    /// entries without checking owner rows. Residual predicates read and validate owners.
    /// # Errors
    /// Ordinary page admission and byte/work bounds apply. Requires a streaming
    /// order and refuses DISTINCT (primary keys already identify unique rows).
    pub fn keys(self) -> Result<QueryPage<E::Key>, Error> {
        observe!(query, {
            let raw = fetch_rows(&self.db, self.schema, self.request, Some(Projection::Keys))?;
            raw.page
                .decode_rows(|bytes| E::Key::from_row_key(E::SCHEMA.decode_key(bytes)?))
        })
    }

    fn entity_page(self) -> Result<QueryPage<E>, Error> {
        fetch_rows(&self.db, self.schema, self.request, None)?
            .page
            .decode_rows(E::decode)
    }

    /// Collect the complete ordered result within a maximum of 0..=512 matching rows.
    /// This maximum replaces the page limit. The work and encoded output budgets apply to the whole call.
    /// # Errors
    /// Returns `TooManyRows` on a proven extra result and `Limit` on inconclusive
    /// work or whole-result byte exhaustion. Refuses cursors.
    pub fn collect_bounded(self, max_rows: usize) -> Result<Vec<E>, Error> {
        self.terminal_page(RowGoal::Complete(max_rows), Self::entity_page)
            .map(|page| page.rows)
    }

    /// Return the first matching entity in query order, or `None` on a proven miss.
    /// Uses a one-row page. For partial pages with resumable progress use `fetch`.
    /// # Errors
    /// Returns the same admission and storage errors as `fetch`. Returns `Limit`
    /// if the work budget ends before a match or exhaustion is established.
    pub fn first(self) -> Result<Option<E>, Error> {
        self.terminal_page(RowGoal::First, Self::entity_page)
            .map(|mut page| page.rows.pop())
    }

    /// Return the only match, or `None` when the query is exhausted without one.
    /// A valid row limit is overridden to probe for two matches. Applies to the
    /// whole query, so a continuation is refused.
    /// # Errors
    /// Returns `MultipleMatches` on a second match and `Limit` if the page is
    /// incomplete before cardinality is known. Ordinary fetch errors apply.
    pub fn try_one(self) -> Result<Option<E>, Error> {
        self.terminal_page(RowGoal::Only, Self::entity_page)
            .map(|mut page| page.rows.pop())
    }

    fn top_page<R>(
        mut self,
        n: usize,
        fetch: impl FnOnce(Self) -> Result<QueryPage<R>, Error>,
    ) -> Result<QueryPage<R>, Error> {
        // Preserve an invalid explicit page limit for ordinary terminal admission.
        if (1..=super::MAX_PAGE_ROWS).contains(&self.request.rows) {
            self.request.rows = n;
        }
        self.terminal_page(RowGoal::Top, fetch)
    }

    fn terminal_page<R>(
        mut self,
        terminal: RowGoal,
        fetch: impl FnOnce(Self) -> Result<QueryPage<R>, Error>,
    ) -> Result<QueryPage<R>, Error> {
        observe!(query, {
            if matches!(
                terminal,
                RowGoal::Top | RowGoal::Only | RowGoal::Complete(_)
            ) && self.request.cursor.is_some()
            {
                return Err(Error::InvalidQuery);
            }
            self.request.rows = terminal.row_budget(self.request.rows)?;
            self.request.goal = terminal;
            let page = fetch(self)?;
            if matches!(terminal, RowGoal::Top | RowGoal::Complete(_)) && page.next.is_some() {
                return Err(Error::Limit);
            }
            Ok(page)
        })
    }

    /// Access revision-bound aggregate jobs for this query.
    #[must_use]
    pub fn retained(self) -> RetainedQuery<'a, E, M> {
        RetainedQuery { query: self }
    }
}

/// A query for starting or resuming a retained aggregate.
pub struct RetainedQuery<'a, E, M: Memory = ic_storage::DefaultMemoryImpl> {
    query: Query<'a, E, M>,
}

#[derive(Clone, Copy)]
enum Projection<'a> {
    Keys,
    Browse(u32),
    Record(&'a TypeSchema),
    Columns(&'a [u8]),
}

impl Projection<'_> {
    fn admit(self, entity: &EntitySchema) -> Result<RowOutput, Error> {
        match self {
            Self::Keys => Ok(RowOutput::Keys),
            Self::Record(record) => admit_projection(entity, record).map(RowOutput::Projected),
            Self::Browse(mask) => Ok(RowOutput::Browse(mask)),
            Self::Columns(columns) => {
                let mut mask = 0;
                for &column in columns {
                    if usize::from(column) >= entity.fields.len() || mask & (1 << column) != 0 {
                        return Err(Error::InvalidQuery);
                    }
                    mask |= 1 << column;
                }
                Ok(RowOutput::Projected(mask))
            }
        }
    }
}

// Reuse named-record metadata/codecs rather than a second value tree or a
// generic executor per output shape. The full transitive graph matters: named
// links compare by identity, which alone cannot establish codec compatibility.
fn admit_projection(entity: &EntitySchema, output: &TypeSchema) -> Result<u32, Error> {
    let TypeBody::Record(fields) = &output.body else {
        return Err(Error::InvalidQuery);
    };
    if fields.is_empty()
        || fields.len() > crate::schema::MAX_FIELDS
        || fields.windows(2).any(|w| w[0].name >= w[1].name)
    {
        return Err(Error::InvalidQuery);
    }
    let mut source = TypeGraph::default();
    let mut target = TypeGraph::default();
    let mut mask = 0;
    for field in *fields {
        let position = entity
            .field_position(field.name)
            .ok_or(Error::InvalidQuery)?;
        let stored = &entity.fields[position];
        if stored.value != field.value || stored.optional != field.optional {
            return Err(Error::InvalidQuery);
        }
        source
            .include(stored.value)
            .map_err(|_| Error::InvalidQuery)?;
        target
            .include(field.value)
            .map_err(|_| Error::InvalidQuery)?;
        mask |= 1 << position;
    }
    if !source.contains(&target) {
        return Err(Error::InvalidQuery);
    }

    Ok(mask)
}

struct Term<'a> {
    tests_presence: bool,
    field: ResolvedField,
    comparison: Comparison,
    operand: TermOperand<'a>,
    or_next: bool,
}

enum TermOperand<'a> {
    Literal {
        bytes: Vec<u8>,
        value: IndexValue<'a>,
    },
    Member {
        item: FieldType,
        needle: MemberNeedle<'a>,
    },
    Field(ResolvedField),
    Length(u32),
}

enum MemberNeedle<'a> {
    Literal(IndexValue<'a>),
    Field(ResolvedField),
}

impl<'a> Term<'a> {
    fn admit(entity: &EntitySchema, predicate: &Predicate<'a>) -> Result<AdmittedTerm<'a>, Error> {
        let left = ResolvedField::resolve(entity, predicate.field)?;
        let (mut selected, mut spans) = (0, 0);
        let position = left.position;
        let field = &entity.fields[position];
        let member = if predicate.comparison == Comparison::Contains {
            member_type(field.value)
        } else {
            None
        };
        let operand = match (predicate.operand, left.member) {
            (QueryOperand::Literal(value), Some(member)) => {
                if !predicate.comparison.supports_record_member() {
                    return Err(Error::InvalidQuery);
                }
                let leaf = member.field();
                predicate
                    .comparison
                    .admit(leaf.value, left.optional(entity), value)?;
                let literal = value.component(left.optional(entity));
                spans |= 1 << position;
                TermOperand::Literal {
                    bytes: literal,
                    value,
                }
            }
            (QueryOperand::Length(length), _) => {
                let selected = left.leaf(entity).value;
                if length_limit(selected).is_none() || !predicate.comparison.is_relational() {
                    return Err(Error::InvalidQuery);
                }
                spans |= 1 << position;

                TermOperand::Length(length)
            }
            (QueryOperand::Field(name), left_member) => {
                let right = ResolvedField::resolve(entity, name)?;
                let right_member = right.member;
                if (left_member.is_some() || right_member.is_some())
                    && member.is_none()
                    && !predicate.comparison.supports_record_member()
                {
                    return Err(Error::InvalidQuery);
                }
                let right_type = right.leaf(entity).value;
                let left_type = member.unwrap_or_else(|| left.leaf(entity).value);
                let compatible = left_type == right_type
                    || matches!(
                        (left_type, right_type),
                        (FieldType::Text { .. }, FieldType::Text { .. })
                            | (FieldType::Blob { .. }, FieldType::Blob { .. })
                    );
                if !compatible
                    || !key::supports(left_type)
                    || (member.is_none() && !predicate.comparison.supports_scalar(left_type))
                {
                    return Err(Error::InvalidQuery);
                }
                if right_member.is_some() {
                    spans |= 1 << right.position;
                } else {
                    selected |= 1 << right.position;
                }

                if let Some(item) = member {
                    spans |= 1 << position;

                    TermOperand::Member {
                        item,
                        needle: MemberNeedle::Field(right),
                    }
                } else {
                    if left_member.is_some() {
                        spans |= 1 << position;
                    } else {
                        selected |= 1 << position;
                    }
                    TermOperand::Field(right)
                }
            }
            (QueryOperand::Literal(value), None) => {
                if let Some(item) = member {
                    if !key::supports(item) {
                        return Err(Error::InvalidQuery);
                    }
                    value.admit(item, false)?;

                    spans |= 1 << position;

                    TermOperand::Member {
                        item,
                        needle: MemberNeedle::Literal(value),
                    }
                } else {
                    let absent = value == IndexValue::Absent;
                    if key::supports(field.value) {
                        selected |= 1 << position;
                    } else if absent
                        && matches!(predicate.comparison, Comparison::Eq | Comparison::Ne)
                    {
                        spans |= 1 << position;
                    } else {
                        return Err(Error::InvalidQuery);
                    }
                    predicate
                        .comparison
                        .admit(field.value, field.optional, value)?;
                    let bytes = value.component(field.optional);

                    TermOperand::Literal { bytes, value }
                }
            }
        };
        Ok(AdmittedTerm {
            selected,
            spans,
            term: Term {
                tests_presence: predicate.tests_presence(entity, &operand),
                field: left,
                comparison: predicate.comparison,
                operand,
                or_next: predicate.or_next,
            },
        })
    }
}
struct AdmittedTerm<'a> {
    term: Term<'a>,
    selected: u32,
    spans: u32,
}

// Operands have already been type-checked. Text and Blob literals carry their
// original bytes, before the durable key codec escapes embedded zeros.
fn admit_literal_size(value: &IndexValue<'_>) -> Result<(), Error> {
    let size = match value {
        IndexValue::Text(text) => text.len(),
        IndexValue::Blob(bytes) => bytes.len(),
        _ => return Ok(()),
    };
    if size > crate::codec::MAX_ROW_BYTES {
        return Err(Error::Limit);
    }
    Ok(())
}

fn scalar_bytes(value: IndexValue<'_>) -> Option<&[u8]> {
    match value {
        IndexValue::Text(text) => Some(text.as_bytes()),
        IndexValue::Blob(bytes) => Some(bytes),
        _ => None,
    }
}

fn consecutive_values(low: IndexValue<'_>, high: IndexValue<'_>) -> bool {
    low.discrete_successor()
        .is_some_and(|next| equal_values(next, high))
}

fn equal_values(left: IndexValue<'_>, right: IndexValue<'_>) -> bool {
    // Admission already checked both enum contracts.
    match (left, right) {
        (IndexValue::UnitEnum { ordinal: a, .. }, IndexValue::UnitEnum { ordinal: b, .. }) => {
            a == b
        }
        _ => left == right,
    }
}

fn length_limit(field: FieldType) -> Option<u32> {
    match key::operand_type(field) {
        FieldType::Text { max_bytes } | FieldType::Blob { max_bytes } => Some(max_bytes),
        FieldType::List { max_items, .. } => Some(max_items),
        FieldType::Named(link) => match (link.definition)().body {
            TypeBody::Map { max_items, .. } | TypeBody::Set { max_items, .. } => Some(max_items),
            _ => None,
        },
        _ => None,
    }
}

fn member_type(field: FieldType) -> Option<FieldType> {
    match key::operand_type(field) {
        FieldType::List { item, .. } => Some(*item),
        FieldType::Named(link) => match (link.definition)().body {
            TypeBody::Set { item, .. } => Some(item),
            _ => None,
        },
        _ => None,
    }
}

// inspect_fields has already validated every item, including the tail after a match.
fn contains_member(
    span: &[u8],
    optional: bool,
    item: FieldType,
    needle: IndexValue<'_>,
) -> Result<bool, Error> {
    let mut reader = Decoder::new(span)?;
    if optional && !reader.boolean()? {
        return Ok(false);
    }
    for _ in 0..reader.nat32()? {
        let value = IndexValue::read(&mut reader, item)?;
        if equal_values(value, needle) {
            return Ok(true);
        }
    }

    Ok(false)
}

// Ascending positions preserve projection field order and bulk lookup slot order.
pub(super) fn set_bit_positions(mut mask: u32) -> impl Iterator<Item = usize> {
    std::iter::from_fn(move || {
        if mask == 0 {
            return None;
        }
        let position = mask.trailing_zeros() as usize;
        mask &= mask - 1;
        Some(position)
    })
}

fn admit_ordered_fields(entity: &EntitySchema, mask: u32) -> Result<(), Error> {
    for i in set_bit_positions(mask) {
        if !key::supports(entity.fields[i].value) {
            return Err(Error::InvalidQuery);
        }
    }

    Ok(())
}

// Grouping, distinct counts and collected DISTINCT share exact tuple equality.
fn comparison_key(
    entity: &EntitySchema,
    mask: u32,
    values: &[IndexValue<'_>],
    scratch: &mut Vec<u8>,
) -> Result<(), Error> {
    build_comparison_key(entity, mask, scratch, |i, _| Ok(values[i]))
}

fn build_comparison_key<'a>(
    entity: &EntitySchema,
    mask: u32,
    key: &mut Vec<u8>,
    mut value: impl FnMut(usize, &crate::FieldSchema) -> Result<IndexValue<'a>, Error>,
) -> Result<(), Error> {
    key.clear();
    for i in set_bit_positions(mask) {
        let field = &entity.fields[i];
        value(i, field)?.append_component(field.optional, key);
        if key.len() > MAX_COMPARISON_KEY {
            return Err(Error::Limit);
        }
    }

    Ok(())
}

fn admit_output(size: usize, limit: usize, used: &mut usize) -> Result<(), Error> {
    if size > limit {
        return Err(Error::RowTooLarge);
    }
    if size > limit - *used {
        return Err(Error::Limit);
    }
    *used += size;

    Ok(())
}

// Check the encoded size before allocation, then charge the capacity actually retained.
fn retain_row_bytes(
    used: &mut usize,
    key_size: usize,
    size: usize,
    copy: impl FnOnce() -> Vec<u8>,
) -> Result<Vec<u8>, Error> {
    let with_key = *used + key_size;
    if with_key + size > MAX_STATE_BYTES {
        return Err(Error::Limit);
    }
    let row = copy();
    let total = with_key + row.capacity();
    if total > MAX_STATE_BYTES {
        return Err(Error::Limit);
    }
    *used = total;
    Ok(row)
}

// Size and copy already validated projection spans using the same field mask.
fn projection_size(spans: &[FieldSpan], mask: u32) -> usize {
    set_bit_positions(mask).map(|i| spans[i].len()).sum()
}

fn copy_projection(bytes: &[u8], spans: &[FieldSpan], mask: u32, size: usize) -> Vec<u8> {
    let mut output = Vec::with_capacity(size);
    for i in set_bit_positions(mask) {
        output.extend_from_slice(spans[i].slice(bytes));
    }

    output
}
#[derive(Clone, Copy)]
enum RowOutput {
    Keys,
    CountPage { covered: bool },
    Entity,
    Projected(u32),
    Browse(u32),
}

impl RowOutput {
    fn mask(self) -> Option<u32> {
        match self {
            Self::Entity | Self::Keys | Self::CountPage { .. } => None,
            Self::Projected(mask) | Self::Browse(mask) => Some(mask),
        }
    }

    // A row that fits a fresh page can be retried without copying any bytes.
    fn encode(
        self,
        bytes: Vec<u8>,
        spans: &[FieldSpan],
        entity: &EntitySchema,
        limit: usize,
        used: usize,
    ) -> Result<Option<Vec<u8>>, Error> {
        let fits = |size| {
            if size > limit {
                Err(Error::RowTooLarge)
            } else {
                Ok(size <= limit - used)
            }
        };
        Ok(match self {
            Self::Entity | Self::Keys => fits(bytes.len())?.then_some(bytes),
            Self::CountPage { .. } => return Err(Error::InvalidQuery),
            Self::Projected(mask) => {
                let size = projection_size(spans, mask);
                fits(size)?.then(|| copy_projection(&bytes, spans, mask, size))
            }
            Self::Browse(mask) => {
                let (keep, size) = browse::fit_fields(mask, entity.primary_mask(), spans, limit)?;
                let size = size + 4;
                fits(size)?.then(|| {
                    let mut row = copy_projection(&bytes, spans, keep, size);
                    row.extend_from_slice(&(mask ^ keep).to_le_bytes());
                    row
                })
            }
        })
    }
}

#[derive(Clone, Copy)]
enum PlanOutput {
    Rows,
    Aggregate { grouped: bool },
    ImmediateCount,
    CountPage,
}

struct Plan<'a> {
    union: Vec<union::Prefix>,
    primary: usize,
    index: Option<&'a IndexSchema>,
    prefix: Vec<u8>,
    // Bind cursors to the admitted path before filter equalities extend its seek.
    cursor_prefix_len: usize,
    fixed_components: usize,
    terms: Vec<Term<'a>>,
    selected: u32,
    // Non-orderable fields need only their validated optional tags, never key slots.
    span_fields: u32,
    binding: [u8; 32],
    row_output: RowOutput,
    distinct: distinct::Strategy,
    sort: Option<Vec<order::SortField>>,
    descending: bool,
}
fn clauses<T>(terms: &[T], or_next: impl Fn(&T) -> bool) -> impl Iterator<Item = &[T]> {
    terms.split_inclusive(move |term| !or_next(term))
}

impl<'a> Plan<'a> {
    fn clauses(&self) -> impl Iterator<Item = &[Term<'a>]> {
        clauses(&self.terms, |term| term.or_next)
    }

    fn admitted_clauses<'p, 'r>(
        &'p self,
        request: &'p Request<'r>,
    ) -> impl Iterator<Item = (&'p [Predicate<'r>], &'p [Term<'a>])> {
        let mut predicates = request.predicates.as_slice();
        self.clauses().map(move |terms| {
            let (clause, rest) = predicates.split_at(terms.len());
            predicates = rest;
            (clause, terms)
        })
    }

    fn use_index(&mut self, entity: &EntitySchema, path: order::IndexPath<'a>) {
        self.index = Some(path.index);
        self.cursor_prefix_len = path.prefix.len();
        self.prefix = path.prefix;
        self.fixed_components = path.fixed;
        self.selected |= entity.key_fields();
    }

    fn for_database<M: Memory>(
        db: &Database<M>,
        entity: &'a EntitySchema,
        request: &Request<'a>,
        projection: Option<Projection<'_>>,
        output: PlanOutput,
    ) -> Result<Self, Error> {
        db.schema.admits(entity)?;
        Self::admit(
            entity,
            request,
            db.schema.fingerprint(),
            db.incarnation,
            projection,
            output,
        )
    }

    fn admit(
        entity: &'a EntitySchema,
        request: &Request<'a>,
        schema: [u8; 32],
        incarnation: [u8; 16],
        projection: Option<Projection<'_>>,
        output: PlanOutput,
    ) -> Result<Self, Error> {
        if !request.within_limits() {
            return Err(Error::Limit);
        }
        if !matches!(output, PlanOutput::Aggregate { grouped: true }) && !request.groups.is_empty()
        {
            return Err(Error::InvalidQuery);
        }
        // Bound literal encoding even when a declaration's maximum exceeds one row.
        for value in request
            .predicates
            .iter()
            .filter_map(|p| match &p.operand {
                QueryOperand::Literal(value) => Some(value),
                QueryOperand::Field(_) | QueryOperand::Length(_) => None,
            })
            .chain(request.index.iter().flat_map(|(_, values)| values.iter()))
        {
            admit_literal_size(value)?;
        }
        let primary = entity
            .primary_position()
            .filter(|&i| !entity.fields[i].optional)
            .ok_or(Error::InvalidQuery)?;
        let mut plan = Self {
            union: Vec::new(),
            primary,
            index: None,
            prefix: prefix(super::ROW_TAG, entity.id, &[]),
            cursor_prefix_len: ENTITY_PREFIX_BYTES,
            fixed_components: 0,
            terms: Vec::new(),
            selected: entity.primary_mask(),
            span_fields: 0,
            binding: [0; 32],
            row_output: match projection {
                None => RowOutput::Entity,
                Some(output) => output.admit(entity)?,
            },
            distinct: distinct::Strategy::Identity,
            sort: None,
            descending: request.descending
                ^ order::primary_descending(request.order.as_deref(), entity),
        };
        for predicate in &request.predicates {
            let admitted = Term::admit(entity, predicate)?;
            plan.selected |= admitted.selected;
            plan.span_fields |= admitted.spans;
            plan.terms.push(admitted.term);
        }
        // Admit every operand before selecting a path, even for empty or
        // contradictory queries. The scanner consumes this one proven choice.
        let order_use = match output {
            PlanOutput::Rows => order::OrderUse::Rows,
            PlanOutput::ImmediateCount | PlanOutput::CountPage | PlanOutput::Aggregate { .. } => {
                order::OrderUse::Aggregate
            }
        };
        match order::select(entity, request, request.order.as_deref(), order_use)? {
            order::Path::Primary => {}
            order::Path::Index(path, descending) => {
                plan.use_index(entity, path);
                plan.descending = request.descending ^ descending;
            }
            order::Path::Filtered { sort } => {
                order::select_filtered_path(entity, request, &plan, None)?
                    .apply_index(entity, &mut plan);
                for term in sort.iter().flatten() {
                    if term.field.member.is_some() {
                        plan.span_fields |= 1 << term.field.position;
                    } else {
                        plan.selected |= 1 << term.field.position;
                    }
                }
                plan.sort = sort;
            }
        }
        if matches!(plan.row_output, RowOutput::Keys) && (request.distinct || plan.sort.is_some()) {
            return Err(Error::InvalidQuery);
        }
        if request.distinct {
            plan.distinct = distinct::admit(entity, request, &plan)?;
            match plan.distinct {
                distinct::Strategy::FirstMatch => plan.sort = None,
                distinct::Strategy::Complete { key_fields } => plan.selected |= key_fields,
                _ => {}
            }
        }
        // Automatic paths already carry their leading equalities. An explicit path
        // can acquire more from its filters after admitting the requested order.
        if request.index.is_some()
            && !request.predicates.is_empty()
            && let Some(index) = plan.index
        {
            for (field, value) in
                fixed::prefix(&index.fields[plan.fixed_components..], entity, request)
            {
                let schema = entity.index_field(field).ok_or(Error::InvalidSchema)?;
                let len = plan.prefix.len();
                value.append_component(schema.optional, &mut plan.prefix);
                if plan.prefix.len() > crate::MAX_INDEX_KEY_BYTES {
                    plan.prefix.truncate(len);
                    break;
                }
                plan.fixed_components += 1;
            }
        }
        if matches!(output, PlanOutput::CountPage) {
            let path = order::select_filtered_path(
                entity,
                request,
                &plan,
                Some(probe::MemberProbe::CountWithRows),
            )?;
            plan.row_output = RowOutput::CountPage {
                covered: path.keys_cover_predicates,
            };
            path.apply_index(entity, &mut plan);
        }
        // Immediate counts and cursorless single-result reads have no continuation.
        if matches!(output, PlanOutput::ImmediateCount)
            || (matches!(request.goal, RowGoal::First | RowGoal::Only) && request.cursor.is_none())
        {
            return Ok(plan);
        }
        if matches!(output, PlanOutput::Rows)
            && let Some(prefixes) = union::prefixes(entity, request, &plan)
        {
            plan.selected |= entity.key_fields();
            plan.union = prefixes;
        }
        if !matches!(request.goal, RowGoal::Top | RowGoal::Complete(_)) {
            plan.bind_cursor(entity, request, schema, incarnation, projection)?;
        }

        Ok(plan)
    }
}

// Cursor framing and DISTINCT equivalence boundaries use the same key decoder.
fn consume_index_component(
    entity: &EntitySchema,
    index: &IndexSchema,
    name: &str,
    remaining: &mut &[u8],
) -> Result<(), Error> {
    let field = entity.index_field(name).ok_or(Error::InvalidQuery)?;

    key::consume_component(remaining, field, index.present_only, Error::InvalidCursor)
}

fn index_owner_suffix<'a>(
    entity: &EntitySchema,
    index: &IndexSchema,
    stored_key: &'a [u8],
) -> Result<&'a [u8], Error> {
    let mut remaining = stored_key
        .get(INDEX_PREFIX_BYTES..)
        .ok_or(Error::InvalidCursor)?;
    for name in index.fields {
        consume_index_component(entity, index, name, &mut remaining)?;
    }
    Ok(remaining)
}

// Entity decoding keeps the read guard through the terminal expression. Projections
// take the page at the statement boundary before decoding their owned bytes.
struct ReadPage<'a, M: Memory> {
    page: QueryPage<Vec<u8>>,
    _read: QueryRead<'a, M>,
}

// Borrowing, admission, execution and request cleanup share one entity-independent boundary.
// Only conversion of the returned bytes remains in the typed public terminals.
#[inline(never)]
#[expect(
    clippy::needless_pass_by_value,
    reason = "own the request so predicate cleanup stays outside entity-specialized terminals"
)]
fn fetch_rows<'a, M: Memory>(
    source: &'a QuerySource<'_, M>,
    entity: &EntitySchema,
    request: Request<'_>,
    projection: Option<Projection<'_>>,
) -> Result<ReadPage<'a, M>, Error> {
    let db = source.read()?;
    let plan = Plan::for_database(&db, entity, &request, projection, PlanOutput::Rows)?;
    let page = execute(&db.map, entity, &request, &plan, ScanTask::Rows)?;
    Ok(ReadPage { page, _read: db })
}

fn execute<M: Memory>(
    map: &Map<M>,
    entity: &EntitySchema,
    request: &Request<'_>,
    plan: &Plan<'_>,
    task: ScanTask<'_, '_>,
) -> Result<QueryPage<Vec<u8>>, Error> {
    execute_inner(
        map,
        entity,
        request,
        plan,
        range::bounds(entity, request, plan)?,
        task,
    )
}

// Retained aggregates use the same traversal, but checkpoint at a work boundary.
// Reserve a maximum candidate before the next fetch, including index/owner keys.
const STEP_INPUT_BYTES: usize = 64 * 1024;
const fn candidate_byte_limit(row_bytes: usize) -> usize {
    row_bytes + 2 * crate::MAX_INDEX_KEY_BYTES
}

enum Scan<'a, R, M: Memory> {
    Primary(R),
    Secondary(R),
    Merged(union::Merge<'a, M>),
}

enum IndexEvidence<'a> {
    Primary,
    Secondary,
    Merged(&'a [StoreKey]),
}

impl<'a> IndexEvidence<'a> {
    fn keys(self, stored_key: &'a StoreKey) -> Option<&'a [StoreKey]> {
        match self {
            Self::Primary => None,
            Self::Secondary => Some(std::slice::from_ref(stored_key)),
            Self::Merged(keys) => Some(keys),
        }
    }
}

struct Candidate<'a> {
    stored_key: StoreKey,
    stored_value: Vec<u8>,
    evidence: IndexEvidence<'a>,
}

impl<R, M: Memory> Scan<'_, R, M>
where
    R: FnMut() -> Option<(StoreKey, Vec<u8>)>,
{
    fn next<'a>(
        &mut self,
        entity: u32,
        keys: &'a mut Vec<StoreKey>,
    ) -> Result<Option<Candidate<'a>>, Error> {
        let (entry, evidence) = match self {
            Self::Primary(next) => (next(), IndexEvidence::Primary),
            Self::Secondary(next) => (next(), IndexEvidence::Secondary),
            Self::Merged(merge) => {
                keys.clear();
                (merge.next(entity, keys)?, IndexEvidence::Merged(keys))
            }
        };
        Ok(entry.map(|(stored_key, stored_value)| Candidate {
            stored_key,
            stored_value,
            evidence,
        }))
    }
}

struct ScanRow<'a> {
    entity: &'a EntitySchema,
    bytes: &'a [u8],
    values: &'a [IndexValue<'a>],
    spans: &'a [FieldSpan],
}

enum ScanOutput<'a, 'state, 'request> {
    Rows,
    Aggregate(&'a mut aggregate::Accumulator<'state>),
    Distinct(&'a mut distinct::Collection),
    Sorted(&'a mut sort::Collection<'request>),
}

// A complete terminal must observe exhaustion. Pageable scans can pause at the
// work boundary; count pages and retained jobs first check for an empty tail.
#[derive(Clone, Copy)]
enum FullChunk {
    RequireExhaustion,
    Pause,
    ProbeEnd,
}

enum ScanTask<'a, 'state> {
    Rows,
    Reduce(&'a mut aggregate::Accumulator<'state>),
    CountPage(&'a mut aggregate::Accumulator<'state>),
    Retained(&'a mut aggregate::Accumulator<'state>, &'a mut usize),
}

fn execute_inner<M: Memory>(
    map: &Map<M>,
    entity: &EntitySchema,
    request: &Request<'_>,
    plan: &Plan<'_>,
    bounds: Option<range::Bounds>,
    task: ScanTask<'_, '_>,
) -> Result<QueryPage<Vec<u8>>, Error> {
    let mut page = QueryPage {
        rows: Vec::new(),
        next: None,
        examined: 0,
        fetched: 0,
        output_bytes: 0,
    };
    let Some(bounds) = bounds else {
        return Ok(page);
    };
    let terminal = range::terminal_key(&bounds, plan.descending);
    let covered = match plan.row_output {
        RowOutput::CountPage { covered } => covered,
        RowOutput::Keys => order::page_covers_predicates(entity, request, plan),
        _ => false,
    };
    let mut scan = if !plan.union.is_empty() {
        Scan::Merged(union::Merge::new(map, plan, &bounds)?)
    } else {
        let next = range::entries(
            map,
            &bounds,
            plan.descending,
            covered && plan.index.is_none(),
        );
        if plan.index.is_some() {
            Scan::Secondary(next)
        } else {
            Scan::Primary(next)
        }
    };
    let mut union_keys = Vec::new();
    let mut distinct_rows;
    let mut sorted_rows;
    let (mut output, page_boundary, mut input_bytes) = match task {
        ScanTask::Reduce(acc) => (
            ScanOutput::Aggregate(acc),
            FullChunk::RequireExhaustion,
            None,
        ),
        ScanTask::CountPage(acc) => (ScanOutput::Aggregate(acc), FullChunk::ProbeEnd, None),
        ScanTask::Retained(acc, bytes) => {
            (ScanOutput::Aggregate(acc), FullChunk::ProbeEnd, Some(bytes))
        }
        ScanTask::Rows => match plan.distinct {
            distinct::Strategy::Complete { key_fields } => {
                distinct_rows = distinct::Collection::new(
                    plan.row_output.mask().ok_or(Error::InvalidQuery)?,
                    key_fields,
                );
                (
                    ScanOutput::Distinct(&mut distinct_rows),
                    FullChunk::RequireExhaustion,
                    None,
                )
            }
            _ if plan.sort.is_some() => {
                sorted_rows = sort::Collection::new(request, plan.distinct);
                (
                    ScanOutput::Sorted(&mut sorted_rows),
                    FullChunk::RequireExhaustion,
                    None,
                )
            }
            _ => (ScanOutput::Rows, FullChunk::Pause, None),
        },
    };
    let full_chunk = if request.goal == RowGoal::Page {
        page_boundary
    } else {
        FullChunk::RequireExhaustion
    };
    let mut component = Vec::new();
    let mut right_component = Vec::new();
    // Only suppress a class already emitted by this traversal.
    let mut previous = if let Some(cursor) = request.cursor.filter(|c| c.resume == Resume::After) {
        distinct::boundary(entity, plan.index, plan.distinct, &cursor.position)?.map(<[u8]>::to_vec)
    } else {
        None
    };
    let candidate_bytes = candidate_byte_limit(entity.max_row_bytes);
    let needs_spans = !matches!(scan, Scan::Primary(_))
        || plan.span_fields != 0
        || match &output {
            ScanOutput::Aggregate(accumulator) => accumulator.needs_spans(),
            _ => plan.row_output.mask().is_some(),
        };
    // Inspection overwrites every declared field's span, including absent fields.
    let mut spans = [FieldSpan::default(); crate::schema::MAX_FIELDS];
    let mut index_info = None;
    while let Some(Candidate {
        stored_key,
        stored_value,
        evidence,
    }) = scan.next(entity.id, &mut union_keys)?
    {
        // Overlapping entries count separately, but an owner is emitted atomically.
        // A fresh page has enough work for every prefix, so a retry makes progress.
        let merged = matches!(evidence, IndexEvidence::Merged(_));
        let index_keys = evidence.keys(&stored_key);
        let cost = index_keys.map_or(1, <[_]>::len);
        if cost > request.work - page.examined {
            if merged && request.goal == RowGoal::Page {
                page.next = Some(plan.cursor(&stored_key, Resume::Retry));
                return Ok(page);
            }
            return Err(Error::Limit);
        }
        page.examined += cost;
        let mut read_bytes = stored_key.len();
        let (owner, bytes) = if covered && index_keys.is_some() {
            let owner = entity.decode_key(&stored_value)?;
            if let Some(index) = plan.index {
                let remaining =
                    index_owner_suffix(entity, index, &stored_key).map_err(|_| Error::Corrupt)?;
                let suffix = if index.unique {
                    &[][..]
                } else {
                    stored_value.as_slice()
                };
                if remaining != suffix {
                    return Err(Error::Corrupt);
                }
            }
            (owner, Vec::new())
        } else if index_keys.is_some() {
            read_bytes += stored_value.len();
            read_index_owner(map, entity, &stored_value)?
        } else {
            (
                entity.decode_key(&stored_key[ENTITY_PREFIX_BYTES..])?,
                stored_value,
            )
        };
        if let Some(used) = input_bytes.as_deref_mut() {
            read_bytes += bytes.len();
            if read_bytes > candidate_bytes {
                return Err(Error::Corrupt);
            }
            *used += read_bytes;
        }
        let mut values = [IndexValue::Absent; crate::schema::MAX_FIELDS];
        if !covered {
            page.fetched += 1;
            entity.inspect_fields(
                &bytes,
                plan.selected,
                &mut values,
                needs_spans.then_some(&mut spans),
            )?;
            let row_key = entity.row_identity(&values)?;
            if let Some(keys) = index_keys {
                let info =
                    index_info.get_or_insert_with(|| crate::__private::RowInfo::new(row_key));
                info.key = row_key;
                // Query ranges contain ordinary index keys. inspect_fields has
                // already validated every list item in the owner row.
                entity.fill_index_components(&values, &bytes, &spans, &mut info.indexes)?;
                for key in keys {
                    validate_index_entry(entity, info, owner, key)?;
                }
            } else if row_key != owner {
                return Err(Error::Corrupt);
            }
        }
        let row = ScanRow {
            entity,
            values: &values,
            bytes: &bytes,
            spans: &spans,
        };
        let matches = covered || row.matches(plan, &mut component, &mut right_component)?;
        // Even DISTINCT has one result on its first match, before constructing a key.
        if matches && request.goal == RowGoal::Complete(0) {
            return Err(Error::TooManyRows);
        }
        let boundary = distinct::boundary(entity, plan.index, plan.distinct, &stored_key)?;
        let duplicate = boundary.is_some_and(|key| previous.as_deref() == Some(key));
        if matches {
            match &mut output {
                ScanOutput::Aggregate(accumulator) => {
                    if accumulator.push(&row, &mut component)?.is_break()
                        || request.goal == RowGoal::First
                    {
                        // The last required match proves the threshold, even at the work boundary.
                        return Ok(page);
                    }
                }
                ScanOutput::Distinct(collection) => {
                    collection.push(entity, request, &values, &bytes, &spans, &mut component)?;
                    // First occurrences follow traversal order, so first() can finish here.
                    if request
                        .goal
                        .filled_ordered_result(collection.rows.len(), request.rows)
                    {
                        break;
                    }
                }
                ScanOutput::Sorted(collection) => {
                    collection.push(entity, plan, &values, &bytes, &spans, &mut component)?;
                }
                ScanOutput::Rows if !duplicate => {
                    request.goal.check_result_count(page.rows.len() + 1)?;
                    let bytes = if matches!(plan.row_output, RowOutput::Keys) {
                        owner.encode()
                    } else {
                        bytes
                    };
                    let Some(row) = plan.row_output.encode(
                        bytes,
                        &spans,
                        entity,
                        request.bytes,
                        page.output_bytes,
                    )?
                    else {
                        page.next = Some(plan.cursor(&stored_key, Resume::Retry));
                        return Ok(page);
                    };
                    page.output_bytes += row.len();
                    page.rows.push(row);
                    if request
                        .goal
                        .filled_ordered_result(page.rows.len(), request.rows)
                        || plan.distinct.finishes_on_match(plan.fixed_components)
                    {
                        return Ok(page);
                    }
                    if let Some(boundary) = boundary {
                        previous = Some(boundary.to_vec());
                    }
                }
                ScanOutput::Rows => {}
            }
        }
        if page.rows.len() == request.rows
            || page.examined == request.work
            || input_bytes
                .as_deref()
                .is_some_and(|used| *used > STEP_INPUT_BYTES.saturating_sub(candidate_bytes))
        {
            if terminal == Some(&stored_key) {
                break;
            }
            match full_chunk {
                FullChunk::RequireExhaustion => continue,
                FullChunk::ProbeEnd if scan.next(entity.id, &mut union_keys)?.is_none() => break,
                FullChunk::ProbeEnd | FullChunk::Pause => {}
            }
            let resume = if boundary.is_some_and(|key| previous.as_deref() != Some(key)) {
                Resume::AfterUnemittedClass
            } else {
                Resume::After
            };
            page.next = Some(plan.cursor(&stored_key, resume));

            return Ok(page);
        }
    }
    match output {
        ScanOutput::Distinct(collection) => {
            page.output_bytes = collection.output_bytes;
            page.rows = std::mem::take(&mut collection.rows);
        }
        ScanOutput::Sorted(collection) => collection.finish(request.bytes, &mut page)?,
        ScanOutput::Rows | ScanOutput::Aggregate(_) => {}
    }

    Ok(page)
}
