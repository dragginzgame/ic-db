//! Transport types shared by the local DB console and its fixture canister.
#![forbid(unsafe_code)]

pub mod browse;
#[cfg(feature = "fixture-codec")]
pub mod fixture_codec;
#[cfg(feature = "schema-inspection")]
pub mod inspection;
#[cfg(feature = "fixture-codec")]
pub mod relations;
pub mod selector;

#[cfg(feature = "host")]
pub mod host;

/// A local query result, in the fixture's positional field order.
#[derive(Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub struct ConsolePage {
    /// Displayed rows and their continuation.
    pub page: DisplayPage,
    /// Examined query candidates.
    pub examined: u32,
    /// Fetched source rows.
    pub fetched: u32,
    /// Encoded result bytes before transport framing.
    pub output_bytes: u32,
}

/// Byte predicates on the fixture payload column.
#[derive(Clone, Default, Debug, serde::Deserialize, serde::Serialize)]
pub struct PayloadFilters {
    /// Inclusive lower bound.
    pub minimum: Option<Vec<u8>>,
    /// Inclusive upper bound.
    pub maximum: Option<Vec<u8>>,
    /// Required prefix.
    pub prefix: Option<Vec<u8>>,
    /// Required suffix.
    pub suffix: Option<Vec<u8>>,
    /// Required contiguous bytes.
    pub contains: Option<Vec<u8>>,
}

/// Entity restrictions shared by ordinary and retained fixture queries.
#[derive(Clone, Debug, Default, serde::Deserialize, serde::Serialize)]
#[cfg_attr(feature = "console", derive(clap::Args))]
pub struct EntityFilters {
    /// Entry.amount >= VALUE.
    #[cfg_attr(feature = "console", arg(long = "min"))]
    pub minimum: Option<u64>,
    /// Entry.category == VALUE.
    #[cfg_attr(feature = "console", arg(long))]
    pub category: Option<u64>,
    /// Document.entry_id == VALUE.
    #[cfg_attr(feature = "console", arg(long))]
    pub entry_id: Option<u64>,
}

/// Local query command in fixture fixture field order.
#[derive(Debug, serde::Deserialize, serde::Serialize)]
pub struct QueryRequest {
    /// Selected entity.
    pub entity: String,
    /// Encoded continuation.
    pub cursor: Option<Vec<u8>>,
    /// Maximum rows per page.
    pub limit: u32,
    /// Restrictions on fixture entity fields.
    pub entity_filters: EntityFilters,
    /// Ordered field specifications.
    pub order: Vec<String>,
    /// Reverse traversal.
    pub descending: bool,
    /// Candidate budget.
    pub work: u32,
    /// Output byte budget.
    pub bytes: u32,
    /// Selected output.
    pub select: selector::FixtureSelect,
    /// Grouping and predicates.
    pub options: QueryOptions,
}

/// Inclusive group result bounds in positional fixture order.
#[derive(Clone, Debug, Default, serde::Deserialize, serde::Serialize)]
#[cfg_attr(feature = "console", derive(clap::Args))]
pub struct GroupBounds {
    /// For grouped summaries, prefix each bound with count:, sum: or avg:.
    /// Keep completed aggregate values >= VALUE, parsed as the exact result type.
    /// Signed sums accept negatives; Decimal results accept fractions at their scale.
    /// Note min/max bounds are literal text in UTF-8 byte order, without normalization.
    /// Integer results reject fractions; threshold text is bounded to 64 bytes.
    #[cfg_attr(feature = "console", arg(long, allow_hyphen_values = true))]
    pub group_min: Option<String>,
    /// Keep completed aggregate values <= VALUE; same exact types as --group-min.
    /// Both bounds are inclusive and apply before ordering or output limits.
    #[cfg_attr(feature = "console", arg(long, allow_hyphen_values = true))]
    pub group_max: Option<String>,
}

/// Actions in the fixed local migration demonstration.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize, strum::FromRepr, strum::IntoStaticStr,
)]
#[repr(u8)]
#[serde(from = "u8")]
pub enum MigrationAction {
    /// Seed the source database.
    Seed = 0,
    /// Freeze ordinary source access.
    Freeze = 1,
    /// Copy a bounded batch.
    Copy = 2,
    /// Validate the target.
    Validate = 3,
    /// Publish the validated target.
    Publish = 4,
    /// Clean up the retired source.
    Cleanup = 5,
    /// Read the published target.
    ReadTarget = 6,
    /// Read the source.
    ReadSource = 7,
    /// Refuse an unknown fixture action without touching backing.
    Unknown = 8,
}

// The fixture takes one raw byte, including invalid actions above the Postcard
// single-byte varint range. Preserve its ordinary error reply for those callers.
impl From<u8> for MigrationAction {
    fn from(value: u8) -> Self {
        Self::from_repr(value).unwrap_or(Self::Unknown)
    }
}

impl serde::Serialize for MigrationAction {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_unit_variant("MigrationAction", *self as u32, self.into())
    }
}

/// Ordering accepted by the local fixture for completed groups.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "console", derive(clap::ValueEnum))]
pub enum FixtureGroupOrder {
    /// The `key` ordering.
    Key,
    /// The `key-desc` ordering.
    KeyDesc,
    /// The `first` ordering.
    First,
    /// The `asc` ordering.
    Asc,
    /// The `desc` ordering.
    Desc,
    /// The `count:asc` ordering.
    #[cfg_attr(feature = "console", value(name = "count:asc"))]
    CountAsc,
    /// The `count:desc` ordering.
    #[cfg_attr(feature = "console", value(name = "count:desc"))]
    CountDesc,
    /// The `sum:asc` ordering.
    #[cfg_attr(feature = "console", value(name = "sum:asc"))]
    SumAsc,
    /// The `sum:desc` ordering.
    #[cfg_attr(feature = "console", value(name = "sum:desc"))]
    SumDesc,
    /// The `avg:asc` ordering.
    #[cfg_attr(feature = "console", value(name = "avg:asc"))]
    AvgAsc,
    /// The `avg:desc` ordering.
    #[cfg_attr(feature = "console", value(name = "avg:desc"))]
    AvgDesc,
}

/// Row operation requested by the local console.
#[derive(Clone, Copy, Debug, serde::Deserialize, serde::Serialize)]
pub enum RowMode {
    /// A resumable page.
    Page,
    /// A page of distinct values.
    DistinctPage,
    /// The best rows within the requested limit.
    Top,
    /// The best distinct rows within the requested limit.
    DistinctTop,
}

/// Options carried together by the query endpoint.
#[derive(Debug, serde::Deserialize, serde::Serialize)]
pub struct QueryOptions {
    /// Row operation and duplicate handling.
    pub rows: RowMode,
    /// Lower and upper group bounds.
    pub group_bounds: GroupBounds,
    /// Group ordering.
    pub group_order: Option<FixtureGroupOrder>,
    /// Row predicates.
    pub filters: RowFilters,
}

/// Local fixture status.
#[derive(Debug, serde::Deserialize, serde::Serialize)]
pub struct Status {
    /// Schema fingerprint.
    pub schema: [u8; 32],
    /// Store incarnation.
    pub incarnation: [u8; 16],
    /// Entry revision.
    pub revision: u64,
    /// Size of the fixture's stable memory in 64 KiB pages.
    pub pages: u64,
}

/// Local schema inspection reply.
#[derive(Debug, serde::Deserialize, serde::Serialize)]
pub struct SchemaResponse {
    /// Fixture status.
    pub status: Status,
    /// Matching entities.
    pub entities: Vec<EntityView>,
    /// Named value types.
    pub types: Vec<TypeView>,
}

/// Inspected entity.
#[derive(Debug, serde::Deserialize, serde::Serialize)]
pub struct EntityView {
    /// Entity name.
    pub name: String,
    /// Primary key field.
    #[serde(rename = "primary_key")]
    pub primary: Vec<String>,
    /// Stored fields.
    pub fields: Vec<FieldView>,
    /// Declared indexes.
    pub indexes: Vec<IndexView>,
}

/// Inspected entity field.
#[derive(Debug, serde::Deserialize, serde::Serialize)]
pub struct FieldView {
    /// Field name.
    pub name: String,
    /// Field type.
    #[serde(rename = "type")]
    pub kind: String,
    /// Optionality.
    pub optional: bool,
    /// Constraints and metadata.
    pub info: String,
    /// Reference target and index.
    pub reference: Option<ReferenceView>,
}

/// Target and supporting index of an inspected reference.
#[derive(Debug, serde::Deserialize, serde::Serialize)]
pub struct ReferenceView {
    /// Store-local name of the referenced entity.
    pub target_entity: String,
    /// Scalar primary-key field on that entity.
    pub target_field: String,
    /// Reverse lookup used by strong references.
    pub index: Option<String>,
    /// Stable target store key for a weak reference within this canister.
    pub weak_store: Option<String>,
    /// Referencing scalar member for a directly embedded record.
    pub member: Option<String>,
}

///
/// IndexView
/// An index in the inspected schema.
///
#[derive(Debug, serde::Deserialize, serde::Serialize)]
pub struct IndexView {
    /// Target of a strong reference over all index components.
    pub reference: Option<String>,
    /// Index name.
    pub name: String,
    /// Component fields in index order.
    pub fields: Vec<String>,
    /// Whether the key must be unique.
    pub unique: bool,
    /// Whether rows with absent components are excluded.
    pub present_only: bool,
    /// Required Boolean membership condition, when declared.
    pub filter: Option<(String, bool)>,
}

///
/// TypeView
/// A named type in the inspected schema.
///
#[derive(Debug, serde::Deserialize, serde::Serialize)]
pub struct TypeView {
    /// Schema name.
    pub name: String,
    /// Type category.
    pub kind: String,
    /// Declared fields, variants or collection roles.
    pub members: Vec<TypeMemberView>,
}

///
/// TypeMemberView
/// One member of a named schema type.
///
#[derive(Debug, serde::Deserialize, serde::Serialize)]
pub struct TypeMemberView {
    /// Member name.
    pub name: String,
    /// Member type.
    #[serde(rename = "type")]
    pub kind: String,
    /// Whether the member permits absence.
    pub optional: bool,
    /// Constraints and metadata.
    pub info: String,
}

///
/// FilterComparison
/// Comparison carried by a fixture filter.
///
#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Copy)]
#[cfg_attr(feature = "console", derive(clap::ValueEnum))]
pub enum FilterComparison {
    /// Equal.
    Eq,
    /// Unequal.
    Ne,
    /// Less than.
    Lt,
    /// At most.
    Le,
    /// Greater than.
    Gt,
    /// At least.
    Ge,
    /// Prefix match.
    StartsWith,
    /// Suffix match.
    EndsWith,
    /// Substring match.
    Contains,
}

///
/// ComparisonFilter
/// A field compared with a typed right operand.
///
#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
pub struct ComparisonFilter<T> {
    /// Left field.
    pub field: String,
    /// Comparison to apply.
    pub op: FilterComparison,
    /// Right operand.
    pub operand: T,
}

///
/// FieldRange
/// Three field names in a range predicate.
///
#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
pub struct FieldRange {
    /// Tested field.
    pub field: String,
    /// Lower end.
    pub lower: String,
    /// Upper end.
    pub upper: String,
}

/// Row predicates carried by the local query and retained-aggregate commands.
#[derive(Clone, Debug, Default, serde::Deserialize, serde::Serialize)]
pub struct RowFilters {
    /// Lower bound, upper bound, prefix, suffix and substring on BinaryObject.payload.
    pub payload: PayloadFilters,
    /// Left field, comparison, right field.
    pub compare: Option<ComparisonFilter<String>>,
    /// Field, comparison and length threshold.
    pub length: Option<ComparisonFilter<u32>>,
    /// Require a value in this optional field.
    pub present: Option<String>,
    /// Require absence in this optional field.
    pub absent: Option<String>,
    /// Field, comparison and exact UTF-8 literal.
    pub text: Option<ComparisonFilter<String>>,
    /// Field and Boolean equality operand.
    pub boolean: Option<(String, bool)>,
    /// Field, inclusive lower field and inclusive upper field.
    pub between_fields: Option<FieldRange>,
    /// Field, lower field and upper field for the strict outside-range comparison.
    pub not_between_fields: Option<FieldRange>,
}

/// Selection shared by the private retained fixture when starting and resuming a job.
#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
pub struct RetainedSelection {
    /// Entity name.
    pub entity: String,
    /// Aggregate selection.
    pub select: selector::FixtureSelect,
    /// Minimum, category and entry ID restrictions.
    pub entity_filters: EntityFilters,
    /// Maximum output groups.
    pub limit: u32,
    /// Inclusive lower and upper group bounds.
    pub group_bounds: GroupBounds,
    /// Completed-group order.
    pub group_order: Option<FixtureGroupOrder>,
    /// Row predicates.
    pub filters: RowFilters,
    /// Input fields and overall descending flag.
    pub order: (Vec<String>, bool),
}

/// One bounded step of a retained fixture query.
#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
pub struct RetainedResume {
    /// Original query.
    pub selection: RetainedSelection,
    /// Retained job handle.
    pub handle: Vec<u8>,
    /// Last saved step.
    pub sequence: u64,
    /// Input work allowance.
    pub work: u32,
    /// Output byte allowance.
    pub bytes: u32,
    /// Maximum results per page.
    pub page_size: u32,
    /// Previous result cursor.
    pub after: Option<Vec<u8>>,
}

/// Display columns, rows and continuation shared by ordinary and retained results.
#[derive(Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DisplayPage {
    /// Display column names.
    pub columns: Vec<String>,
    /// Display cells in column order.
    pub rows: Vec<Vec<String>>,
    /// Encoded continuation for a paged read.
    pub next: Option<Vec<u8>>,
}

/// Progress reported by the local fixture after one retained query step.
#[derive(Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RetainedProgress {
    /// Last saved step.
    pub sequence: u64,
    /// Candidates examined so far.
    pub examined: u64,
    /// Input bytes examined so far.
    pub input_bytes: u64,
    /// Encoded result bytes in this step.
    pub output_bytes: u64,
    /// Current phase and any completed result.
    pub phase: RetainedPhase,
}

/// Only a completed job has output.
#[derive(Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum RetainedPhase {
    /// Additional input remains.
    Running,
    /// Completed rows and continuation.
    Complete(DisplayPage),
    /// Source rows changed.
    Invalidated,
    /// Job lifetime elapsed.
    Expired,
}

impl RetainedPhase {
    /// Name used by console progress messages.
    #[must_use]
    pub const fn label(&self) -> &'static str {
        match self {
            Self::Running => "Running",
            Self::Complete(_) => "Complete",
            Self::Invalidated => "Invalidated",
            Self::Expired => "Expired",
        }
    }
}

/// Decode up to `max_bytes` complete hexadecimal byte pairs, accepting either case.
/// An empty string represents an empty byte sequence.
#[must_use]
pub fn decode_hex(digits: &str, max_bytes: usize) -> Option<Vec<u8>> {
    fn nibble(byte: u8) -> Option<u8> {
        match byte {
            b'0'..=b'9' => Some(byte - b'0'),
            b'a'..=b'f' => Some(byte - b'a' + 10),
            b'A'..=b'F' => Some(byte - b'A' + 10),
            _ => None,
        }
    }
    let (pairs, trailing) = digits.as_bytes().as_chunks::<2>();
    if !trailing.is_empty() || pairs.len() > max_bytes {
        return None;
    }
    pairs
        .iter()
        .map(|&[hi, lo]| Some(nibble(hi)? << 4 | nibble(lo)?))
        .collect()
}

/// Render bytes using two lowercase hexadecimal digits per byte and the supplied display prefix.
#[must_use]
pub fn lowercase_hex(bytes: &[u8], prefix: &str) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::with_capacity(prefix.len() + bytes.len() * 2);
    output.push_str(prefix);
    for &byte in bytes {
        output.push(char::from(DIGITS[usize::from(byte >> 4)]));
        output.push(char::from(DIGITS[usize::from(byte & 15)]));
    }
    output
}
