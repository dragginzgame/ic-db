# ic-db

IC DB uses IC Storage 0.80.6 named allocations and its V1 directory and B-tree. Stores created with 0.80.0 through 0.80.5 reopen directly. Existing 0.78 and 0.79 backing requires export with the previous release and import into fresh storage. IC DB owns the row, index and job codecs.

A fresh design workspace for a smaller embedded Internet Computer database.
This repository explores replacing IcyDB's accumulated mechanisms with a system
built around broad bounded fluent queries and familiar attribute-based schemas.
SQL, joins and window functions are excluded. This is a multipurpose IC database;
application-defined schemas and broad capabilities drive its design. The private
Toko GitHub repository is a secondary compatibility target, not the architectural
guide. Recorded consumer queries can inform compatibility checks.
It does not replace IcyDB yet.
`db entities`, `db schema` and fluent query demonstrations run against the local fixture.
From an application checkout, run `db explorer -p <schema-package>` to browse its compiled schemas. [Set up the schema owner](crates/ic-db-explorer/README.md#browse-an-applications-compiled-schemas). Run `make explorer` to open the records fixture. [Explorer setup and desktop launcher](crates/ic-db-explorer/README.md)

For an installed application that exposes inspection, use `canic db inspect --help`.
Ordinary Rust iteration handles result mapping; the Canic adapter owns product
endpoints. Broad schema types and constrained resumable aggregation are required.
Shared execution and measured monomorphization growth are explicit design concerns.

Start with the [proposed system design](docs/design/ic-db-system-design.md):
capability contracts, authoritative state, schema evolution,
query/write paths, experiments and conditions for proceeding.

The [qualification guide](qualification/README.md#sqlite-reference-and-ic-db-measurements) lists SQLite result checks and IC DB measurements on PocketIC.

IcyDB's local checkout and private [icydb-legacy](https://github.com/dragginzgame/icydb-legacy)
repository are frozen by maintainer decision pending this experiment.
Read-only research remains allowed; development and
delivery require an explicit decision to resume. Existing work and data are retained.

The first M1 product slice now lives in `crates/ic-db` (shared runtime) and
`crates/ic-db-macros` (attribute authoring and typed codecs). It creates and reopens
exactly admitted schemas, persists signed/unsigned 8/16/32/64/128-bit integers,
U256, Ulid, Date, Timestamp, Duration, Decimal, finite floats, Bool, Principal,
Account/Subaccount and bounded Text/Blob with optional
values, maintains indexes and entity revisions, and applies bounded final-state
batches with required/optional integer, Ulid, Principal, Account or Subaccount references and indexed restricted deletion. This is
experimental: there is no production compatibility promise or deployment.

Compiled schema v1 changes every store fingerprint from 0.27.8. To retain data, export it with the previous executable, then import it into a fresh allocation. Opening the old backing refuses before reading rows. Cursors and migration checkpoints bound to the old fingerprints cannot resume under the new executable.

M3 now has a first product maintenance boundary. Construct a
`SchemaTransition::new(&source, &target, "widen-amount", 1, fixed_inputs)`, then
consume the live handle with `db.begin_maintenance(&transition)`. Ordinary access
closes durably. `Maintenance::resume(memory, &transition)` requires the exact
identity; dropping its handle leaves the source frozen. Its pre-copy `cancel()`
restores the original manifest so source-compatible code can reopen.
`maintenance.source_page::<Source>(&source, after, 32, 128 * 1024)` reads frozen
entities through their explicit source decoder, in primary-key order. Continue
until `next` is absent. Its bounded cursors survive compatible resume but refuse
changed transitions or source revisions; they are read positions, not copy checkpoints.
`begin_copy` now binds a fresh host-provided target allocation and returns
`SchemaCopy`. Its `copy_next::<Source, Target>` transforms bounded pages, rebuilds
indexes through batch commits and saves progress atomically with each chunk.
Copy every source entity, preserving its name and primary keys. Use
`next_entity()` to select its typed transform in schema-name order, including
empty source entities. Use `copy_unchanged::<E>` for an unchanged entity.
An entity introduced by the target schema starts empty and needs no copy step.
If an existing row gains an optional reference to it, set the field to `None`
during copy. After publication, one batch can insert the referenced row and
set the field to its key. A present reference, including key zero, must resolve.
`CopyStep.complete` means every source entity is copied. References,
including cycles, validate against the complete target before publication; ordinary
writes retain their existing checks. Managed timestamps retain their values by
role, including explicit field renames; adding/removing roles or changing their
values refuses. Both allocations stay closed to ordinary access.
`cancel_step` removes bounded target entries before reopening source.
`validate_next` checks both collections in bounded passes; only after it completes
can `publish` atomically open target and retire source. It returns the target
database handle, and the host selects that allocation for subsequent opens.
After an interruption, call `SchemaCopy::resume` with the same allocations,
schemas and transition. Its read-only `status()` reports `Copying(entity)`,
`Validating`, `ReadyToPublish`, or `Cancelling`. Continue with the matching
bounded operation. Publication is an explicit host decision. A handle that
completes cancellation reports `Cancelled`; drop it and reopen the source.
Publication preserves source rows, indexes and revisions while closing its admission.
Once host retention obligations permit deletion, `RetiredSource::resume` requires
the exact transition and both incarnations; `cleanup_step` removes at most 32
retired entries per call and preserves the retired manifest. It never opens target.
Allocation reuse and physical shrink are not provided by cleanup.
Host adapters own access control. Run
`make m3-maintenance` for the focused native/Wasm probe.
`make m3-references` separately qualifies a 256-row migration with cross-chunk
reference pairs, delayed validation refusal and safe cancellation.
`make m3-jobs` checks retained aggregate access and independent job cleanup while
maintenance closes the source, then resumption after supported cancellation.
For a visible local example, `make db` then `db migration-demo` runs a fixed
six-row transformation, upgrades the temporary canister during copying, resumes,
validates, publishes and cleans the retired source. It widens `Item.amount` from
Nat64 to Nat128 and adds an indexed label; final rows come from that new index.
The existing query fixture stays separate. No deployed database is accessed.

Use the field constants generated by `#[entity]` in fluent Rust queries:

```rust
let page = db.query::<Entry>()
    .eq(Entry::CATEGORY, 1_u64)
    .gte(Entry::AMOUNT, 40_u64)
    .descending()
    .limit(20)
    .work_limit(100)
    .fetch()?;
```

Use `.by_id(id)` to compose a primary-key lookup with a projection or existence check,
for example `db.query::<Entry>().by_id(id).select(|row| row.amount).first()?`.
It accepts the raw key or an `Id<Entry>`. Use `db.get::<Entry>(id)?` for the whole row.

For an optional request filter, use `.eq_if_some(Entry::CATEGORY, category)`.
A supplied category uses the same equality predicate and cursor as `.eq()`.
Omitting it leaves the query unrestricted by category. Use `.filter_absent()`
when the stored field itself must be absent.

For a scalar inside a named record, join the two generated field constants.
The query checks the member against the entity's compiled schema before scanning.

```rust
const AMOUNT: &str = ic_db::field_path!(Product::PRICE, Price::AMOUNT);
let page = db.query::<Product>().gt(AMOUNT, minimum).order_asc(AMOUNT).limit(10).fetch()?;
```

An absent price or amount matches `filter_absent(AMOUNT)`. This first version
supports literal comparisons and bounded sorting one record deep. Both kinds of absence
sort together before present amounts in ascending order. The primary key breaks ties.
A nonunique single-field index may select a scalar member of a record, for example `index(field = "price.amount")`. Both the record and its member may be optional. Offers missing either the price or the amount sort together before present amounts in ascending order, with the primary key breaking ties.
Primitive-backed `#[newtype]` members use the underlying scalar order. Unit
enums use canonical variant-name order and require an operand of the declared
enum type. Text uses UTF-8 byte order and Blob
uses raw byte order. The 512-byte physical key limit includes escaped zeros,
the terminator, the index header and the owner key.
For example, an entity can declare
`index(name = "by_reading", fields = ["first.right"])`. Ordinary `.eq()` selects
the index. For an ordered range, combine `.gte(path, low).lt(path, high)` with
`.order_asc(path)`. A sibling field can still filter the resulting rows.
The full member path is part of the schema fingerprint. If a record
declares a field called `name`, `Record::NAME`
denotes that field and `<Record as ic_db::Value>::NAME` denotes the type.

For an entity with a unique compound index on `issuer` and `subject`, use
ordinary equality filters. The result is an `Option<UserRoute>`:

```rust
let route = db.query::<UserRoute>()
    .eq(UserRoute::ISSUER, identity.issuer())
    .eq(UserRoute::SUBJECT, identity.subject())
    .try_one()?;
```

The schema’s unique index enforces one owner per pair at write time.
When you have the generated key, `db.get_unique(&key)?` returns the same
optional entity on a standalone database, a read guard or a mounted session.
Use `try_one()` when a second match is an error and `first()` when the first
match in order is sufficient. For known primary keys, `db.get::<E>(key)?`
returns one optional row. To hydrate a page, `db.get_many::<E>(&keys).fetch()?`
accepts raw keys or IDs collected with `row.id()` and returns one optional row
per supplied position, up to 128 in one call (`GetMany::<E>::MAX_KEYS`). To read only the fields you need,
use `db.get_many::<Document>(&keys).select(|r| (r.title, r.score)).fetch()?`.
It accepts the same keys and preserves missing and repeated positions.

A complete unique-key lookup examines at most one candidate, including when
`fetch_as::<R>()` selects only the fields in a result record. For a general
scan, `first()` returns `Error::Limit` if work runs out before finding a match
or proving the range empty. Use `fetch()` to resume such scans.

Use `query.collect_bounded(max_rows)?` when the caller needs the entire result.
For example, `query.work_limit(512).select(|r| r.id).collect_bounded(100)?`
returns all matching IDs in query order or an error. The row cap can be zero.
The default work budget is 128 candidates and the encoded output budget is
128 KiB for the whole call. Named projections use `collect_bounded_as::<R>`.
`Error::TooManyRows` means the query found an extra result beyond the caller’s cap.
If work or total output bytes run out before it can decide, it returns `Error::Limit`.
For a pageable query, restart with `fetch()` and follow its cursor to finish the read.
A single row larger than the output allowance still returns `Error::RowTooLarge`.

Omit `using_index` for default primary-key result order. Filter operands must match the exact
declared type. Pass a borrowed `String` or `Vec<u8>` directly, such as
`.eq(Document::TITLE, &title)`. A byte literal such as `b"abc"` is a Blob operand.
A Canic endpoint can expose an optional bounded byte string for a continuation.
Encode it with `QueryCursor::to_bytes`; admit incoming bytes with
`QueryCursor::from_bytes` before calling `.after(&cursor)`. The database checks
the cursor’s query binding and key shape during execution.
`page.next` resumes the same query through `.after(&cursor)`;
an empty page can still carry a continuation. IC DB automatically caps each
query response at 128 KiB of encoded rows. Transport framing remains host-owned. This first slice supports AND
clauses over top-level ordered scalar/unit-enum comparisons. `make m2-queries` checks its native/Wasm
boundaries. The local CLI constructs its documented subset of fluent operations.

Use `filter_any` for a bounded OR clause, combined with other filters using AND:

```rust
let page = db.query::<Entry>()
    .eq(Entry::CATEGORY, 1_u64)
    .filter_any(&[
        (Entry::AMOUNT, ic_db::Comparison::Lt, 20_u64),
        (Entry::AMOUNT, ic_db::Comparison::Ge, 50_u64),
    ])
    .fetch()?;
```

Every comparison across `filter` and `filter_any` counts toward the same eight-term
bound. Empty OR clauses and oversized requests return `Error::Limit` at execution.
All operands are validated even when another alternative matches. With explicit ordering by a fixed-width scalar primary key, a row query can merge
literal equality ranges on ordinary single-field nonunique indexes. This applies to
`filter_any` across fields and `filter_in` on one field. Overlapping entries consume
work independently and return the owner once. Other queries retain their usual path. Clauses also work with aggregates and with DISTINCT when its existing
whole-class predicate proof holds. Clause boundaries and operands bind cursors and
retained jobs.

Presence filters also work on optional blobs, lists, records, enums, sets and maps:

```rust
let page = db.query::<ListRow>()
    .filter_present(ListRow::LABELS)
    .fetch()?;
```

`Ne(Absent)` selects present values, including empty containers; `Eq(Absent)`
selects absence. Required fields reject absent operands. This does not enable
ordering or value comparisons on otherwise unsupported types.

For membership on one field, use the equivalent equality shorthand:

```rust
let page = db.query::<Entry>()
    .filter_in(Entry::ID, &[1_u64, 3])
    .fetch()?;
```

The list must be nonempty and shares the same eight-comparison budget. Duplicate
members count toward that bound but never duplicate results. Optional absence
can be included directly, for example
`.filter_in(Document::PRIORITY, &[None, Some(3_u64)])`. No member is coerced or
discarded before validation. The supplied order binds cursors/jobs, and the same
ordered equality clause can resume work started through `filter_in`. When the field is the next component of the selected key,
the scan covers the requested interval including all tied owners. Intervening candidates still consume work.

Use `filter_not_in(Entry::ID, &[1_u64, 3])` to exclude listed values.
It is equivalent to consecutive `Ne` filters, including their cursor/job identity.
Absent fields remain eligible unless the list includes absence.
The list must be nonempty; every member consumes the same comparison budget and
undergoes exact admission. Reordering it changes continuation identity.

Text fields also accept exact prefixes, suffixes and substrings:

```rust
let page = db.query::<Document>()
    .filter(Document::NOTE, ic_db::Comparison::StartsWith, "alpha")
    .filter(Document::NOTE, ic_db::Comparison::Contains, "preview")
    .filter(Document::NOTE, ic_db::Comparison::EndsWith, ".png")
    .fetch()?;
```

These comparisons are case-sensitive and perform no Unicode normalization. An empty
operand matches every present text value, including empty text; absence never
matches. The operand must fit the declared text byte limit. Other field types
refuse; `Contains` is substring search, not collection membership. They work with `filter_any` and with `filter_groups` on
completed text min/max results, including retained jobs. A mandatory `StartsWith`
can seek on the first index field after its fixed prefix, using exact escaped
UTF-8 bytes. Empty prefixes include present empty text and exclude absence.
`EndsWith`, `Contains`, OR alternatives and unseekable fields remain residual
filters under the chosen scan's work budget.

Mandatory primary-key `Eq`, `Lt`, `Le`, `Gt` and `Ge` filters seek directly to
their intersected range on primary traversal. For example:

```rust
let page = db.query::<Entry>()
    .gte(Entry::ID, 100_u64)
    .lt(Entry::ID, 200_u64)
    .fetch()?;
```

Rows outside that range consume no candidate budget and are not inspected for
corruption. Contradictory bounds return an empty result after validating all
operands. Selected secondary-index paths apply the same comparisons to the first
field after their fixed prefix. For index `(category, id)` with category fixed,
an `id` range therefore skips unrelated IDs. Equal values include every trailing
component and owner; optional ranges exclude absence. OR alternatives, later
fields and derived bounds exceeding 512 bytes remain residual filters.
Continuations intersect the range in either direction, including output-byte
retries. Counts and retained aggregates use the same traversal.

Request field ordering without naming an index:

```rust
let page = db.query::<Entry>()
    .eq(Entry::CATEGORY, 1_u64)
    .order_desc(Entry::ID)
    .fetch()?;
```

`order_by` accepts up to four distinct ordered fields and adds the primary key as
the final tie-breaker. All fields share the selected direction. Equality filters
can fix index components; the engine prefers a path that proves the complete
order. Without one, it scans the complete input, retains the best requested
1–32 rows, then sorts them. The maximum work allowance admits 512 candidates. If another candidate remains,
the query returns `Limit` even for `limit(1)`.
Sort keys are capped at 4096 bytes and retained key/output
buffers at 128 KiB. This fallback returns no continuation and refuses `after`;
an explicit `using_index` still has to supply the requested order.
Both entity and projected results are supported, including ordering by fields
outside the projection. Byte limits apply to the selected output after sorting;
overflow refuses rather than returning a partial result. Without `order_by`,
the existing primary/explicit-index order remains unchanged.

Chain `order_asc(field)` and `order_desc(field)` in priority order. To replace the entire order, use `order_by(&fields)` for ascending fields or `order_by(&terms)` for individual directions. A later chained field appends to that order.
Its implicit primary key is ascending; `.descending()` reverses the complete
order. Constant fields may have different directions without preventing index
traversal. Otherwise mixed directions use the same bounded complete sorter.
Sorted `distinct()` accepts inherently unique results or an explicit order starting with
all varying projected fields, in any sequence. A mandatory literal equality
fixes a field, so its position in the order is immaterial. It removes duplicates before applying `limit` and
output bytes. The sorter keeps the best `limit` distinct tuples within 128 KiB and
uses their projected keys for equality. Every candidate consumes scan work,
including duplicates and candidates that fall outside the result window.

Sparse indexes (`present_only`) can supply order when filters exclude absence
for every optional indexed field. For example, `Ne` with `IndexValue::Absent`,
a range comparison or a text match proves presence; `Ne` with a present value
does not. Every alternative in a proving OR clause must exclude absence on the
same field. This also applies to `using_index`; incomplete paths still refuse.

For a queue, `index(name = "ready", field = "priority", filter(pending = true))` stores one entry per pending row. Use `.eq("pending", true).order_asc("priority")` to page through it. A replacement that changes the flag adds or removes the entry in the same commit. The filter accepts one required top-level primitive Bool, and the index accepts nonunique top-level key fields. For fluent reads, including an explicit `using_index`, the planner requires a matching literal equality in a mandatory clause. Adding or changing a filter on an existing store requires a schema transition.

Use an ordinary named record for selective output, with exact matching field
names, types, optionality and bounds:

```rust
use ic_db::design::prelude::*;

#[record(fields(
    field(name="id", value(item(prim="Nat64"))),
    field(name="amount", value(item(prim="Nat64")))
))]
struct Summary {}

let page = db.query::<Entry>()
    .gte(Entry::AMOUNT, 40_u64)
    .fetch_as::<Summary>()?;
```

For a scalar or an unnamed tuple, select the fields directly. These queries return
a page of IDs and a page of three-tuples respectively. Each page carries its cursor.

```rust
let ids = db.query::<Entry>().eq(Entry::CATEGORY, 1_u8)
    .order_asc(Entry::ID).select(|e| e.id).fetch()?;
let rows = db.query::<Entry>().eq(Entry::CATEGORY, 1_u8)
    .select(|e| (e.id, e.amount, e.category)).fetch()?;
```

Enable IC DB’s `explain` Cargo feature to inspect a page before fetching it. For example:

```rust
let query = db.query::<Entry>().eq(Entry::CATEGORY, 1_u8)
    .order_asc(Entry::ID).select(|e| e.id);
let plan = query.explain()?;
println!("{plan:?}");
let page = query.fetch()?;
println!("examined {}, fetched {}", page.examined, page.fetched);
```

The plan shows the selected index (`None` means primary), equality prefix, range predicates, residual filters, scan direction and whether a bounded sort is required. Only the fetch visits stored entries and reports actual work. Use `.explain_as::<Summary>()` for a named record projection.

For one result, use `.select(|e| e.id).first()` for the first match or
`.select(|e| e.id).try_one()` to check that at most one row matches.

The tuple may contain two to four distinct top-level fields in any order.
Resume with the same fields in the same order. The selector runs once, before the scan.

The named-record example returns `QueryPage<Summary>` without decoding a full `Entry`. Byte limits
count the projected record, while the complete source row is still validated.
Output records need no stored schema registration. Projection cursors require the
same selected fields; aliases, coercions and nested field paths are not implemented.

Add `.distinct()` to remove duplicate projected tuples across pages:

```rust
use ic_db::design::prelude::*;

#[record(fields(field(name="category", value(item(prim="Nat64")))))]
struct CategoryOnly {}

let page = db.query::<Entry>()
    .order_by(&[Entry::CATEGORY])
    .distinct()
    .fetch_as::<CategoryOnly>()?;
```

In this example the category index keeps equal categories together. Add
`.gte(Entry::AMOUNT, 40_u64)` to return each category with at least one
qualifying entry. A page can end after an entry fails that filter. Follow
`next` even on an empty page so a later entry in the same category can qualify.
Full entities and projections containing the primary
key are already unique and allow ordinary filters. A lookup fixing the complete
unique key can select a record-valued field with DISTINCT: at most one row can
match. Sparse unique indexes require proof that the matching rows are indexed.
Duplicate candidates also consume work.
Continuation preserves duplicate suppression; live pages do not provide a frozen
input for exact aggregates.

Other projections of ordered scalar/unit-enum fields use one bounded complete
scan, including nonadjacent duplicates and filters varying within a class:

```rust
let categories = db.query::<Entry>().distinct().fetch_as::<CategoryOnly>()?;
```

This returns the first matching occurrence of each tuple in traversal order,
with `next: None`. It retains at most 32 tuples, comparison keys of at most 4096
bytes and 128 KiB of key/row buffers. The query's `limit` is a result capacity for
this path: exceeding it, the combined output-byte budget, or the work budget
returns `Limit`, never a partial result. Even a scan ending exactly at the work
budget can refuse until exhaustion is observed. An individually oversized row
returns `RowTooLarge`. For a scan spanning calls, start a retained job with
`start_distinct::<K>` and page the completed result with `resume_distinct::<K>`.
The job can hold up to 255 tuples if their state fits its 16 KiB frame.
Try `db query Entry --select category --distinct` in the fixture CLI.

Check existence without fetching an entity or counting all matches:

```rust
let result = db.query::<Entry>()
    .gte(Entry::AMOUNT, 40_u64)
    .exists()?;
```

`result.value` is true after the first validated match, or false after observing
the end of the input. If the last candidate uses the last unit of work and
fails the filter, the result is false. If another candidate remains, the same
scan returns `Limit`. The result occupies
one byte; `limit` does not truncate input. Like scalar counts, this terminal
refuses cursors, DISTINCT, input ordering and group modifiers. It validates every
examined row, but stops before inspecting rows beyond the first match.
Try `db query Entry --select exists --work 1` in the local fixture.

Use `.count()` for whole-entity and filtered row counts. For example:

```rust
let count = db.query::<Entry>()
    .eq(Entry::CATEGORY, category)
    .work_limit(512)
    .count()?
    .value;
```

An unfiltered count reads maintained entity metadata. An indexed count can use fixed leading fields and a range on the next field, including a range on the first field. When the index enforces every filter, the engine counts entries within the work budget. A four-entry range succeeds with `work_limit(4)` and returns `Limit` with `work_limit(3)`.
A range defined entirely by primary-key equality or inequalities (`<`, `<=`,
`>`, `>=`) counts physical row keys within the same budget. Other filters use
row execution. Metadata and key-only counts trust stored
counts and keys. Use `.count_validated()` for diagnostics that check each visited
row and its selected index entry. [Measured count paths](qualification/README.md#prefix-count-paths-0234)

Other bounded count examples:

```rust
let count = db.query::<Entry>().gte(Entry::AMOUNT, 40_u64).count()?;
let groups = db.query::<Entry>().limit(1).group_count::<CategoryOnly>()?;
let categories = db.query::<Entry>().count_distinct::<CategoryOnly>()?;
let notes = db.query::<Document>().count_field(Document::NOTE)?;
```

`count.value` is the number of matching rows. `groups.value` contains records with
`key` and `count`; the limit selects completed groups, never input rows. Grouping
supports ordered scalars/unit enums, including optional absence, in an exact named
record. No index is required; output is ascending by the tuple's canonical field
name order. Results include examined/fetched and encoded-byte counts.

`count_field("field")` counts present values of any top-level stored type; present
empty text, blobs and collections count. `group_count_field::<Record>("field")`
applies that rule within each group and retains all-absent groups with count zero.
`count_distinct::<Record>()` counts projected tuples, including absent values,
using a bounded set of comparison keys. Its count is unaffected by `limit`.
`group_count_distinct::<KeyRecord, Record>()` applies the same rule within each
group. An all-absent group has one distinct tuple; repeated tuples count once.
Key and operand projections may overlap. Group filters/order apply to completed
Nat64 counts, before output limits. Each set retains at most 32 distinct keys;
all groups share the existing 128-KiB state allowance. Output filtering cannot
hide cardinality or state exhaustion. Scalar distinct counts retain no projected
records, and both forms use the same tuple codec and distinct reducer.

These operations finish synchronously or refuse. A scan can consume its exact
work budget and finish. If another candidate remains, it returns `Error::Limit`. Group state has separate caps of 32 groups, 4096 bytes per
comparison key and 128 KiB retained key/output bytes. Output byte exhaustion also
refuses instead of returning partial counts. Cursors, DISTINCT and explicit input order
are not aggregate compositions. Retained grouped operations and completed-output
pagination use the separate job contract below.

Count, numeric sums, and integer, Decimal and finite float averages also have retained variants. The host creates or
opens an `AggregateJobs` store in a separate governed allocation. When upgrading
from the map-based job format, finish or retire retained jobs under the old
executable, then create a fresh job allocation with a fresh incarnation. This
change applies only to retained aggregates.

Given that store and host-captured timestamps:

```rust,ignore
let handle = db.query::<Entry>().start_count(&mut jobs, now, expires)?;
let step = db.query::<Entry>().work_limit(64)
    .resume_count(&mut jobs, &handle, 0, now)?;
// On the next call, reconstruct the query and supply step.sequence.
```

`start_sum::<Record>`/`resume_sum::<Record>` and
`start_avg::<Record>`/`resume_avg::<Record>` use the same result shapes as their
synchronous counterparts. Average retains the exact total and present count,
then divides and rounds once at completion to the input float width or the declared Decimal scale with
ties to even. Both operation and result scale are bound to the job; a sum cannot
resume as an average. `JobOutcome` is `Running`, `Complete(value)`, `Invalidated` or `Expired`;
partial totals are never results. Older sequence numbers return saved progress
without advancing again. Any real source-entity change invalidates unfinished
work; completed results retain their original revision. Same-code reopen/upgrade
preserves jobs. Database/schema/query/algorithm/result mismatches refuse intact.
Handles carry identity, not authorization; the host owns caller checks and time.

`start_min::<Record>`/`resume_min::<Record>` and
`start_max::<Record>`/`resume_max::<Record>` retain scalar extrema using the same
exact single-field projection and ordering as synchronous `min`/`max`. Absent
operands are ignored; empty/all-absent input completes with `None`. Persist only
the winning record, reconstructing its comparison key on resume. Minimum and
maximum have separate identities. A provisional winner must fit the whole-job
state bound, but output bytes apply only to the completed winner.
`start_group_min::<KeyRecord, Record>`/`resume_group_min::<KeyRecord, Record>`
and the matching `group_max` start/resume methods retain one optional winner per
group. All-absent groups remain present with `None`; grouping and operand fields
may overlap. Finish all input before group filtering, ordering and the total
limit. These terminals return `GroupPage` and support `group_page` below, within
the same 32-group and 16 KiB whole-job limits.

The limits are 16 jobs per store, 16 KiB per encoded job, a one-hour
maximum lifetime and one million examined candidates per job. Each advance uses
the query's 1–512 candidate limit and a 64 KiB source row/key budget. A step always admits its first candidate. It pauses before another fetch if the remaining budget cannot fit the entity’s largest candidate.
Output bytes bound the completed result. Expired jobs still occupy a slot until
`cleanup_expired(now, limit)` (1–16 removals) or `cancel(&handle)` releases it;
neither promises that underlying stable memory shrinks. These operations run
synchronously in an update message. A later trap rolls back job changes too.
`make m2-jobs` checks the native and Wasm contract. `db query` uses synchronous
aggregates. `db aggregate Entry --select category,min:amount --work 2 --page-size 1`
uses retained jobs, displays each call's progress and completed result pages, then
cancels the temporary job. Count, field/DISTINCT count and min/max/sum/avg of amount
are supported, optionally grouped by category. Document supports row/note/priority
counts, DISTINCT notes, note/priority min/max and priority/score sums, optionally
grouped by `entry_id`. DecimalRow supports row/field/DISTINCT counts and
min/max/sum/average of `value` or
optional `maybe`, optionally grouped by `zone`, using the existing scale-2 result
records. An all-absent field has present count zero and DISTINCT count one;
count thresholds are integers. All-absent scalar extrema/sums/averages return no value; grouped results retain
the group with `—`. `--min` and `--category` filter Entry rows; `--entry-id`
filters Document rows. `--group-min`, `--group-max` and `--group-order` select
completed groups. Either bound is optional; together they form an inclusive
range applied before ordering, total output limits and pagination.
Thresholds use the exact result type: signed sums accept negative values and
Decimal results accept fractions at the declared scale. Grouped note min/max
bounds are literal text, including empty strings, ordered by UTF-8 bytes without
normalization. They exclude absent results; `None` is ordinary text, not an absence
marker. Quote empty or whitespace-containing bounds in shell commands and at
`db>` (for example, `query Document --select entry_id,min:note --group-min ''`).
The console accepts single/double quotes and backslash escapes; it performs no
variable, wildcard or command expansion. Incomplete quoting refuses before any
database call and returns to the interactive prompt.
Integer fractions,
overflow and threshold text above 64 bytes per bound refuse. A valid inverted
range selects no groups. `--limit`
caps the total selected groups across pages, independently of `--page-size`;
it never truncates aggregate input. The CLI follows server cursors
without accumulating values itself. Each invocation uses the local disposable
fixture; this command does not connect to a deployed database. See `db aggregate
--help` for per-call work and group-page options.

`start_distinct::<Record>` and `resume_distinct::<Record>` enumerate up to 255
distinct projected tuples within one 16 KiB job frame. To keep the first matching
value in traversal order, use `order_groups(GroupOrder::FirstOccurrence)`. For
example, `.order_by(&[Entry::CATEGORY]).descending()` visits categories in
descending order and breaks ties by descending primary key when the category
index supplies that order. Repeat the same ordering on resume. A query that
needs a sort returns `InvalidQuery` before allocating a job.

In the local fixture, this visits category 1 from highest ID to lowest, then
category 0 in the same direction:

```sh
db aggregate Entry --select distinct:amount --group-order first --order-by category --desc --work 2 --page-size 2
```

`start_count_distinct::<Record>`/`resume_count_distinct::<Record>` retain an exact
count of projected tuples using the same equality as synchronous `count_distinct`.
Duplicates across steps count once, including an absent tuple; empty input counts
zero. At most 32 distinct comparison keys fit inside the 16 KiB whole
job frame. Saved keys are validated on resume. Cardinality/frame/output refusal
preserves progress; `limit` never truncates input or relaxes the retained-set bounds.

`start_group_count_distinct::<KeyRecord, Record>` and
`resume_group_count_distinct::<KeyRecord, Record>` retain those sets per group,
returning `Complete(GroupPage<GroupCount<K>>)`. The projections may overlap, and an
all-absent tuple contributes one to its group. Admit at most 32 groups and 32 keys
per group, with all sets and progress fitting the same 16 KiB job frame.
Group/operand projections and completed-group selection bind the job. Finish
input before filtering/order/limit; output selection never relaxes state bounds.

`start_group_count::<KeyRecord>`/`resume_group_count::<KeyRecord>` retain row counts
per exact grouping key, including absent keys. They share synchronous grouping's
equality, group predicates and ordering. `limit` selects completed groups and is
bound to the job along with `filter_groups` and `order_groups`; work and output-byte
allowances can change. Finish all input before returning `Complete(GroupPage<GroupCount<K>>)`.
Empty input completes with empty `rows` and no `next` cursor.

`start_count_field`/`resume_count_field` and
`start_group_count_field::<KeyRecord>`/`resume_group_count_field::<KeyRecord>`
take a field name before the job-store argument. They count present values of
any top-level stored type, including empty text, blobs and collections. All-absent
groups retain count zero. The field name binds the job even when required; switching
fields or using a row-count terminal refuses. Limits and checkpoint formats are
shared with row counts.

`start_group_sum::<KeyRecord, Record>`/`resume_group_sum::<KeyRecord, Record>` and
`start_group_avg::<KeyRecord, Record>`/`resume_group_avg::<KeyRecord, Record>` use
the same lifecycle and return `Complete(GroupPage<GroupValue<K, R>>)`. Each group keeps
an exact total and present count; absent operands do not enter either. All-absent
groups return `None`, distinct from a present zero. Averages round once at the
declared result scale. Finalize every group before filtering/order/limit, so an
overflow in an excluded group still refuses. Key/result types, operation and
result scale bind the job; output/state refusal preserves the saved checkpoint.

All retained grouped resume methods now return `GroupPage { rows, next }` rather
than a vector. Use `.rows` for ordinary Rust mapping while keeping `.next`.
Without `group_page`, the complete selected result must still fit the response.
On resume, `.group_page(size, after)` returns at most 1–32 groups; use `None` first
and then `page.next.as_ref()`. This setting is separate from the query's bound
total `limit`, and applies only to retained grouped resume terminals.

Pages enumerate the immutable completed result, so later source writes cannot
move groups across pages. Page size may change. Byte exhaustion
leaves the unreturned group for the next page; an oversized first group returns
`RowTooLarge`. The 30-byte `GroupCursor` is bound to the job handle and a validated
result position. Version 3 covers every position. When upgrading from 0.33.1, discard saved group cursors and resume the same completed job with `group_page(size, None)` to obtain a fresh first page. Retrying a current cursor reads the same position until expiry or cancellation.
It is a logical position, not an authorization token or proof of prior enumeration.

Retain at most 32 groups inside the 16 KiB **whole job frame**, including
progress, key-record bytes and reducer state. This is a tighter retained-state envelope than the
synchronous grouping budget; large keys/groups can therefore refuse with `Limit`.
Filtering or limiting output cannot relax it. Refused advancement leaves the prior
checkpoint intact. Groups use the same job collection, revision gate and cleanup;
comparison keys are reconstructed with the owned codec rather than stored twice.

`.min::<Record>()` and `.max::<Record>()` accept an exact **single-field** record
projection and return `Aggregate<Option<Record>>`. They preserve ordered scalar
and unit-enum types, ignore absent operands, and return `None` for empty/all-absent
input. For optional fields, a present result retains the record's `Some(value)`.
No index is required; the scanner retains only the current winner. The comparison
key is bounded to 4096 bytes; the retained record uses the existing row bound.
All matching input must complete within the work budget, regardless of `limit`.
Only the final record's bytes count toward the engine output limit (zero when no result).
An oversized provisional winner does not reject a smaller final answer.

```rust
let minimum = db.query::<Entry>().min::<AmountOnly>()?;
let maximum = db.query::<Entry>().max::<AmountOnly>()?;
let grouped = db.query::<Entry>().group_max::<CategoryOnly, AmountOnly>()?;
```

`group_min::<KeyRecord, ValueRecord>()` / `group_max::<KeyRecord, ValueRecord>()`
return `Aggregate<Vec<GroupValue<KeyRecord, ValueRecord>>>`. Each result has
`key` and `value: Option<ValueRecord>`. An absent key still forms a group, and an
all-absent group retains `None`; empty input has no groups. Key and operand
projections may overlap. Group counts and extrema share the 32-group/128-KiB
retained-state bounds, including winner growth and replacement. Output follows
canonical key order and is limited only after the full input completes. Encoded
output bytes count both records, excluding transport option framing.

`.filter_groups(comparison, operand)` adds an AND term to the completed aggregate
value. `.filter_groups_any(&[(comparison, operand), ...])` adds a nonempty OR
clause, ANDed with other group filters. All group comparisons share an eight-term
budget, separate from input filters; every operand is admitted even if another
alternative matches. Counts require `u64`; extrema require the exact source
type; sums require the declared result type. Absent extrema support equality/inequality; range comparisons require
presence. `.order_groups(GroupOrder::AggregateAscending)` or
`AggregateDescending` sorts completed groups, breaking ties by ascending group key.
Absent extrema sort first ascending, last descending. `GroupOrder::Key` is the
default ascending canonical tuple order; `KeyDescending` reverses that tuple,
including absence ordering, before output limits or completed-output pages.
The CLI exposes these as `--group-order key` and `--group-order key-desc`.
These modifiers refuse on row queries and scalar aggregates.

```rust
let groups = db.query::<Entry>()
    .gte(Entry::AMOUNT, 40_u64)
    .filter_groups(ic_db::Comparison::Ge, 2_u64)
    .order_groups(ic_db::GroupOrder::AggregateDescending)
    .limit(1)
    .group_count::<CategoryOnly>()?;
```

All input and retained-state bounds apply before group filtering. Output limits
and bytes apply after filtering and ordering; an excluded group uses no output
bytes. Final sorting is bounded by the existing 32-group cap.

For example, retain groups with at most one or at least five rows:

```rust
let groups = db.query::<Entry>()
    .filter_groups_any(&[
        (ic_db::Comparison::Le, 1_u64.into()),
        (ic_db::Comparison::Ge, 5_u64.into()),
    ])
    .group_count::<CategoryOnly>()?;
```

The same filters work on retained grouped jobs. Clause boundaries bind the job;
a singleton OR clause has the same identity as an ordinary group filter.

Scalar integer `.sum::<Record>()` returns `Aggregate<Option<Record>>`. The record
selects one field by name, preserving optionality; its integer type may match or
widen the source within the same signed/unsigned family. Unsigned results may
widen to U256. For example, a Nat64 amount can explicitly produce a Nat128 total:

```rust
use ic_db::design::prelude::*;

#[record(fields(field(name = "amount", value(item(prim = "Nat128")))))]
struct TotalAmount {}
let total = db.query::<Entry>().sum::<TotalAmount>()?;
```

Absent operands are ignored; empty/all-absent input returns `None`, while present
zero returns a record. I256/U256 accumulators retain exact totals before checking
the declared result range. Signed cancelling prefixes can exceed that result range;
final overflow and U256 accumulator overflow return `ArithmeticOverflow`.
No decimal or float conversion occurs. Work exhaustion refuses without a partial
sum. Output limits never truncate input; final result bytes use the ordinary codec.
Decimal sums retain the source field's declared scale and optionality. Coefficients
accumulate exactly in I256 and must fit i128 at that scale on completion, even if
normalizing trailing zeros could fit a different representation. Rescaling and
integer/Decimal conversion refuse; there is no rounding. Group filters accept
Decimal operands under the same declared-scale rules as ordinary comparisons.

Float32 and Float64 sums use a result field of the same width and optionality. The reducer
accumulates exactly and rounds once to nearest with ties to even, including
after resumption. A final result outside the finite range after rounding returns
`ArithmeticOverflow`. For example, summing `[1e16, 1.0, -1e16]` returns `1.0`.
For either float width, `.avg()` and `.group_avg()` divide the exact total by the present count
before rounding. Averaging two maximum finite values returns that maximum,
even though their sum exceeds the finite range.

`.group_sum::<KeyRecord, ResultRecord>()` uses the same numeric rules and returns
`Aggregate<Vec<GroupValue<KeyRecord, ResultRecord>>>`. It retains absent keys
and all-absent groups. Group predicates must use the declared result type, so a
Nat128 total requires a `u128` operand:

```rust
let groups = db.query::<Entry>()
    .filter_groups(ic_db::Comparison::Ge, 100_u128)
    .order_groups(ic_db::GroupOrder::AggregateDescending)
    .group_sum::<CategoryOnly, TotalAmount>()?;
```

Every group must finalize successfully before selection. Overflow in an excluded
group still refuses the query. Final result encoding counts toward the existing
state cap, even when an output filter would remove every group. Min, max and sum
share `GroupValue` (renamed from `GroupExtremum`); no schema attributes change.

`.avg::<Record>()` and `.group_avg::<KeyRecord, Record>()` accept all integer
widths (including U256) and Decimal inputs. The result record preserves the field
name and optionality and declares a Decimal scale from 0 to 28:

```rust
use ic_db::design::prelude::*;

#[record(fields(field(name = "amount", value(item(prim = "Decimal", scale = 2)))))]
struct AverageAmount {}
let average = db.query::<Entry>().avg::<AverageAmount>()?;
```

Accumulate an exact total and present count, then divide and round once to nearest
with ties to even: 1.245 becomes 1.24, and 1.255 becomes 1.26 at scale 2, with the
same rule for negative values. Empty/all-absent input returns `None`; a rounded
zero is present. The result must fit an i128 coefficient at the declared scale;
overflow refuses instead of reducing precision. Group filters and ordering use
the rounded Decimal values, with the usual ascending key tie-breaker. All groups
must finish successfully before output selection. No floating-point conversion,
per-row rounding or persisted job state is introduced.

The [first matched scalar comparison](docs/design/ic-db-system-design.md#first-matched-scalar-comparison)
measures a smaller host and lower operation costs than frozen SQL-disabled IcyDB
for one 32-row workload; it does not establish full-product parity or savings.
That workload does not qualify rich types or broader reference/query combinations,
and does not complete M1. Secondary indexes now
support Nat/Int8/16/32/64/128, U256, Ulid, Date, Timestamp, Duration, Decimal,
finite Float32/Float64, Account/Subaccount,
Principal, Bool, bounded Text and unit-enum fields, including
optional values, compound keys and uniqueness. Optional unique indexes explicitly
require `present_only`; ordinary indexes retain absent values. Primary keys support supplied signed/unsigned 8–128-bit integers, U256, Ulid, Principal, Account and Subaccount;
references must match the target’s exact key type.
For Principal identities, declare `pk(field = "id")` and an `id` field with
`value(item(prim = "Principal"))`. Lookup, delete and page cursors take
`ic_db::Principal` directly. Ordering is length first, then bytes; the empty
management principal is a valid identity, distinct from an absent reference.
`db schema` shows the `PrincipalKey` example and its indexed self-reference.
Account/Subaccount primary keys use the same field declarations with
`prim = "Account"` / `"Subaccount"`. Account ordering is owner then effective
subaccount. An absent and explicit-zero subaccount always name the same key;
the database does not treat that alias as a second row or an update.
`db schema` shows `AccountKey` / `SubaccountKey` with mutual references.
An optional reference's `None` has no target; `Some(id)` requires a surviving
target. A bounded list can declare the same `references(entity = "Entry")` on
its field. The engine maintains one reverse link per distinct target in that list.
The sum of declared list-reference item limits on one entity may be at most 32.
Unlinking the last dependant and deleting its target can share one batch.

An entity can enforce one scalar reference inside a directly embedded named record. `member` names the field inside the record that stores the target key. Here `Details.parent_id` holds an optional `Parent.id` of type Nat64.

```rust
#[record(fields(field(name = "parent_id", value(opt, item(prim = "Nat64")))))]
pub struct Details {}

#[entity(
    store = RecordsStore,
    pk(field = "id"),
    index(name = "by_parent", field = "details.parent_id"),
    fields(
        field(name = "id", value(item(prim = "Nat64"))),
        field(name = "details", value(opt, item(is = "Details")),
              references(member = "parent_id", entity = "Parent")),
    )
)]
pub struct Owner {}
```

The database uses `by_parent` for both queries and restricted deletion. An absent record or member has no target. The record can be reused elsewhere with different integrity rules. This declaration accepts one direct member per embedded field. Collections, indirect records and deeper member paths remain outside this form.
A top-level scalar reference can use the referencing entity’s primary key for restricted deletion.
For example, a page with `pk(fields = ["parent_id", "page"])` and `references(entity = "Parent")`
on `parent_id` needs no separate index on that field. A scalar `pk(field = "parent_id")` also works.
The primary key supplies this lookup even when secondary indexes exist for queries. Omit
`index` from `references(...)` on the leading primary field. For a populated store whose
previous schema used a secondary index for this reference, export with the previous version
and import into fresh storage before cutover. Keeping the index still changes the admitted fingerprint.

Schemas no longer require numeric entity or index IDs. Entity names default to
the Rust type name; index names default to ordered fields such as `"category,id"`.
Optional `name` overrides provide stable explicit identities. References use
`references(entity = "Entry")`, with `index = "entry_id,score"` only when reverse
selection is ambiguous. Rust resolves imports and module paths; full logical names
define durable identity. The fixture now uses
IcyDB's two-stage approach: host-only `ctor` registration, followed by validated
schema assembly generated for the target. This is implemented for scalar entities;
named records and payload enums participate through typed fields. See the
[shared schema](qualification/ic-db-m1-records-schema/src/model.rs) and its
[build script](qualification/ic-db-m1-records-schema/build.rs).
Records use `#[record(fields(...))]` and enums use
`#[enum_(variant(name = "Ready"), variant(name = "Data", value(item(is = "Details"))))]`.
Both retain the empty-struct authoring style. Fields use `value(item(is = "Type"))`;
optional values add `opt`. Recursive values can use `item(indirect, is = "Self")`
and need a finite base case. Encoding, decoding and stored-row inspection share
32-level, 256-structured-value and a default 16 KiB encoded-row bound. For larger rows, set the entity’s `max_row_bytes` (up to 131072) and the blob or text field’s `max_bytes`. Use integer bytes or a quoted whole number with units. For example, `max_row_bytes = "64 KiB"` allows 65,536 encoded bytes, and `max_bytes = "30 KB"` allows 30,000 payload bytes. Equivalent sizes have the same schema fingerprint. Allow room for all fields and framing. A maximum-size row consumes the full 128 KiB write payload budget.

The row bound participates in schema identity. To reopen a store created with the former implicit 4 KiB limit, declare `max_row_bytes = 4096` on each entity that used that default. Widen existing stores through a schema transition.

Complete encoded secondary-index
keys are limited to 512 bytes, including namespace and any primary-key suffix.
Oversized keys refuse before mutation; non-indexed values retain their row/field
bounds. Semantics version 2 refuses older wider-key contracts intact. Lists use
`value(many, max_items = 3, item(prim = "Nat16"))`, or a named item type;
adding `opt` gives `Option<Vec<T>>`. Order and duplicates are preserved, with
at most 256 collection items across the entire row and an explicit per-list maximum.
Named scalar sets use `#[set(item(prim = "Int16"), max_items = 3)]` on an empty
struct, producing a tuple wrapper over `BTreeSet<i16>`. Fields refer to that type
with `item(is = "Scores")`. Stored elements must be strictly increasing in logical
order; duplicates and out-of-order data refuse. Sets share the collection budget.
`db schema` shows `ListRow`, recursive `ListNode`, and each reachable
record/enum/set/map definition once, including payload types and recursive links.
`SetRow` and its `Scores` definition are also available for inspection.
Maps use `#[map(key(prim = "Int16"), value(opt, item(prim = "Text", max_bytes = 4)), max_items = 3)]`
on an empty struct, producing a tuple wrapper over `BTreeMap<i16, Option<String>>`.
Keys are ordered scalars or unit enums; values may also be lists or named types. Stored duplicate
or descending keys refuse without overwriting values. Map entries share the row's
collection budget, and their nested contents consume the same budget. Inspect
`MapRow`/`Rates` and recursive `MapTree` with `db schema`.
`value(item(prim = "U256"))` uses `ic_db::U256` (an IC DB wrapper around ethnum), with exact 32-byte
big-endian storage and secondary-index keys. Optional values and collection
elements/keys retain all 256 bits. Inspect `BigNumbers` with `db schema`.
Use `From`/`Into` to cross between `ic_db::U256` and `ethnum::U256` when calling supplier-specific integer APIs.
Scalar sums preserve U256 and explicitly refuse accumulator overflow.
`prim = "Float32"` / `prim = "Float64"` use finite `ic_db::Float32` /
`ic_db::Float64` wrappers. Construct with `try_new(value)`; NaN/infinities refuse,
while either signed zero becomes positive zero. Row bytes, ordering, uniqueness
and collection keys agree on that canonical value. Inspect `FloatRow` with
`db schema`. Aggregate arithmetic and cross-type coercion remain separate work.
`prim = "Account"` / `prim = "Subaccount"` use the re-exported Platform Types
`ic_db::Account` and `ic_db::Subaccount` (32 bytes). An account's absent and
explicit-zero subaccounts share one identity and encoding; decoding returns
`None` for that default. Account ordering compares the owner first, then the
effective subaccount. In rows and keys, the default uses a one-byte tag. A
nondefault subaccount uses the tag plus 32 bytes. Standalone Subaccount fields
and keys use the same encoding. For an optional standalone field, absence takes
one byte, a present zero takes two, and a present nonzero value takes 34.
Existing stores using the earlier encoding of either type refuse to open with
the new schema.
Inspect `AccountRow` with `db schema`; the Info column shows byte widths.
`prim = "Ulid"` uses `ic_db::Ulid`, with exact 16-byte storage and ordered keys.
Construct supplied values with `Ulid::from_bytes`, `Ulid::from_u128`, or parse
canonical uppercase 26-character text. `db schema` shows `UlidRow`. The `ulid` dependency's default RNG feature is disabled.
Declare `pk(field = "id")` with `id` of `prim = "Ulid"` to use ULID primary keys.
`get`, `delete` and `page` then accept ULIDs, including typed continuation keys.
Omit the key on the typed insert to generate it synchronously and get the committed row:

```rust
let row = session.insert_input(KeyRow::insert().value(42))?;
let id = row.id;
```

Supply `.id(existing_id)` to keep a caller-owned identity. Inspect `KeyRow`
and its mixed-key references with `db schema`.
To issue an ID separately in a canister update or native application, call:

```rust
let id = Ulid::generate_prand();
```

For a private sequence, hold the returned generator and call `next_id()`:

```rust
let mut ids = Ulid::generator_prand();
let first = ids.next_id();
let second = ids.next_id();
```

To seed an owned sequence with fresh IC entropy, use `Ulid::generator().await?`.
Construction makes one bounded management request and can return
`UlidEntropyError`. Obtain the generator before starting a synchronous write batch.
On native targets, the same APIs use the system clock. Pseudorandom issuance
seeds each thread once from the OS, and the fresh constructor seeds each owned
sequence from the OS. On the IC, both owned generators use canister time.

On the IC, the first call to `Ulid::generate_prand()` in a new heap hashes the
canister principal and current canister version once.
A new millisecond starts at that 80-bit suffix; further IDs at equal or earlier
times increment it. An ordinary upgrade starts a new stream with a new version.
Subsequent calls advance that stream locally. IDs are predictable;
the 79-bit seed allows collisions between streams. Applications requiring
ordering across upgrades can own and checkpoint a generator.

`UlidGenerator::generate(operation_timestamp, randomness)` offers explicit
issuance from a `Timestamp` and 10 host-provided random bytes. Equal/backward time
increments the preceding suffix; invalid time and exhaustion refuse unchanged.
Each generator instance advances its own stream independently of the canister helper.
The host owns that stream and any upgrade checkpoint via `last()` / `resume_after()`.
Resetting state can repeat IDs, and issuance before a normally refused batch can
leave gaps. The application supplies the generated ID when constructing its row.

Use `.filter_ulid_time(Event::ID, date.utc_timestamp_range())` to list IDs
whose embedded millisecond falls on a UTC day. Read an existing ID’s embedded
time with `id.timestamp()`. Its `utc_date()` returns `None` beyond year 9999.
A ULID primary key supplies
the time ordering directly. To select by the time the database actually
inserted a row, filter its managed creation timestamp instead.

Entity fields can now declare literal defaults, for example
`field(name = "count", value(item(prim = "Nat16")), default = 7)`.
The first supported defaults are integers, Bool and bounded Text. Construct a
typed insert with `batch.insert_input(MyEntity::insert().id(1))?`, then commit the
batch normally. The returned row is prepared, not yet persistent. Setters supply
explicit values; `.label(None)` keeps optional absence even if `label` has a
default. Omitted optional fields without defaults become `None`; missing required
fields refuse. Fully specified `batch.insert(&row)` remains available.
For a repeated report, select the declared unique index by its generated key type.
The components come from the insert input, so the caller supplies them once.

```rust
let outcome = session.insert_if_absent::<DiscoveryByWalletAndProject>(
    Discovery::insert().wallet(wallet).project(project).note(note),
)?;
```

`InsertOutcome::Inserted(row)` carries the committed row. `AlreadyPresent`
preserves the existing ID, fields and timestamps. Invalid inputs, missing
references and conflicts on other keys still return errors.

Defaults never run on replacement, decode or reopen. Changing a declared default
changes the schema contract; it does not silently backfill stored rows. Inspect
`DefaultRow` with `db schema`. Nested-record and primary-key literal defaults are not yet
supported; no existing authoring attributes were removed.

Place the timestamp option immediately after `fields(...)`. Use `timestamps` for both
`created_at` and `updated_at`, `timestamps(created_at)` for creation time alone, or
`timestamps(updated_at)` for the time of the last change. Each generated field counts
toward the 32-field limit and can be indexed. For a custom field name or timestamp
newtype, declare a nonoptional field with `managed = "created_at"` or
`managed = "updated_at"`. Each role may appear once. Begin writes with `Batch::new()` or the mounted session’s `batch()`.
Each atomic batch admits up to `Batch::MAX_MUTATIONS` (512) staged row mutations across its
entities and up to 128 KiB of encoded new-row payload. Each insert, replace, upsert or delete
counts once. Index maintenance is internal. Exceeding either budget returns `Error::Limit`
while staging that mutation. Propagate the error and drop the batch to abandon the request.

To delete children that belong to one parent, stage one page per call. In this
example the caller has already checked permission and eligibility to delete the list.

```rust
let mut batch = db.batch();
let page = batch.delete_page::<Member>(Member::LIST_ID, list_id, 100)?;
if page.exhausted {
    batch.delete::<List>(list_id)?;
}
batch.commit()?;
Ok(page.exhausted)
```

Choose a page limit from 1 to 512. With the example limit of 100, exactly 100
matches finish in one call because IC DB checks the next index key. Reserve one
batch slot for each final write. On `false`, repeat the operation with the same
parent ID. Each call reads committed rows. Use an ordinary secondary index
starting with the selected field, such as `["list_id", "principal"]`.
Standalone databases expose `db.stage_delete_page::<Member>(&mut batch, Member::LIST_ID, list_id, 100)?`.
A staging error preserves earlier batch contents. A commit error applies none
of that batch, including final parent writes.

The batch captures one operation time. The insert builder omits
managed setters, and direct fully authored inserts refuse for these entities.
For replacement, read the entity, change authorable fields and call `replace`.
Commit rejects changed or stale managed values, preserves creation and sets update
time only on a real change. Session `replace` returns the stored row, including its update time. No-op replacements preserve timestamps and revisions; real changes with
a clock earlier than stored time refuse. Decode/reopen never assign time. Inspect
`ManagedRow` with `db schema` for the roles beside their units in **Info**.

The reusable schema type library lives in `ic_db::types`. Import a type from that module or use its full path in `item(is = "...")`. Application-specific types can live in the application’s shared schema crate and use the same field syntax.

Use `field(name = "subject", value(item(is = "NonAnonymousPrincipal")))` for
a required project owner. Construct it with `NonAnonymousPrincipal::try_from(principal)?`.
Ordinary `Principal` fields still accept the anonymous identity. The management
canister principal is valid for both types. Applications still decide who may act
as the owner. A domain-specific wrapper can use
`#[newtype(item(prim = "Principal"), validate(non_anonymous))]`.

For text, use `#[newtype(item(prim = "Text", max_bytes = 200), validate(non_blank, max_chars = 50))]`.
Construct the named type with `try_from(String)`. Either rule can appear on its own.
`max_chars` counts Unicode scalar values and `max_bytes` bounds UTF-8 storage.
`non_blank` requires a character outside Unicode White_Space and preserves the input.

Valid principal values use the existing Principal encoding independently in storage and
on Wire. Retained row reads reject an anonymous subject with `Error::Corrupt`,
including when a projection skips the subject. Serde rejects it at the endpoint
boundary. Changing an existing field to the checked type changes the schema
fingerprint. For a populated store, use an explicit transition and resolve any
anonymous owners before publishing the target.

For an entity-local sequence, declare `pk(field = "id", auto_increment)` on a
required primitive `Nat32` or `Nat64` field. A session insert such as
`db.insert_input(Log::insert().message(message))?` returns the row with its
assigned ID. A mounted batch’s `insert_input` returns a provisional row so another
row in the batch can reference it. With a raw `Database` and a detached `Batch`,
use `db.stage_insert(&mut batch, input)?`, then commit that batch to the store.

IDs start at one for each entity in each store. A successful commit advances
the counter. Failed batches consume no IDs, deleting rows preserves the counter,
and exhaustion returns `ArithmeticOverflow`. Rebuild a provisional batch if
another batch committed its ID first. Explicit-key inserts are refused;
replacement and upsert can update an existing row. Supplied-key entities and
ULID issuance keep their existing policies.

Integer primary keys use the same `pk(field = "id")` declaration. Lookups, deletes
and page cursors use the exact Rust field type; references do not implicitly
widen or change signedness. `SignedKey` and `WideKey` demonstrate Int128/U256
primary keys and mutual references.

Primary and secondary keys support up to four fields. For an association identified by two required fields, declare
`pk(fields = ["wallet", "project"])`. On an entity named `Membership` this
generates `MembershipKey { wallet, project }`. Pass that key to
`db.get::<Membership>(key)?`, `by_id`, bulk lookup, replacement selection or
deletion. Inserts and replacements derive the same key from the row. A query
such as `db.query::<Membership>().eq("wallet", wallet).order_asc("project")`
pages one wallet in project order. Equality on any consecutive leading fields bounds the scan, regardless of the order in which you add those predicates. For a primary key such as `(wallet, project, collection)`, fixing wallet and project seeks directly to that project’s collections. Exact lookups require every component.

A compound primary key may also include required schema-defined unit enums and
`Timestamp`. For `pk(fields = ["collection_id", "kind", "bucket", "bucket_start"])`,
fix the first three fields with `eq`, then use `filter_range` on `bucket_start`
to seek to a half-open time window. On the same series,
`lt("bucket_start", from).order_desc("bucket_start").first()` seeks to the
latest bucket strictly before `from`. Enum components follow canonical variant-name
order. Timestamp components follow signed Unix-millisecond order.

To reference a membership, declare two required source fields of the matching
types and `index(fields = ["wallet", "project"], references(entity = "Membership"))`.
The index enforces existence of the pair and restricts deletion. Each component
can also declare its own ordinary field reference. Use a scalar ID and compound
unique index when the pair may change while the row keeps its identity.

`prim = "Date"` uses `ic_db::Date`, a Gregorian day from `0000-01-01` through
`9999-12-31`. Use `Date::try_new(year, month, day)`, `Date::parse("2024-02-29")`
or checked epoch-day construction. Four-byte storage and signed ordered keys
preserve dates before 1970. To query a Timestamp field by UTC calendar day,
use `.filter_range(Event::CREATED_AT, date.utc_timestamp_range())`.
The exclusive end keeps midnight out of the preceding day and allows an
existing timestamp index to bound the search. Given a stored timestamp,
`timestamp.utc_date()` returns its UTC day, or `None` outside years 0000–9999. Inspect `DateRow` with `db schema`.
`prim = "Timestamp"` and `prim = "Duration"` use `ic_db::Timestamp` and
`ic_db::Duration`. Both store exact eight-byte millisecond values: signed Unix
milliseconds for timestamps, nonnegative milliseconds for durations. Use
`from_millis` for exact values or their explicit unit/text constructors.
Timestamp sub-millisecond conversion floors before 1970; duration sub-millisecond
conversion explicitly truncates. Value arithmetic saturates at the type boundary;
text parsing refuses overflow. Inspect `TimeRow` with `db schema`. Managed time
policies use the batch clock described above. A Duration sum returns exact elapsed
milliseconds and refuses overflow. A Duration average rounds once to the nearest
millisecond, with ties to even. Both return a Duration.
`value(item(prim = "Decimal", scale = 2))` stores exact decimal values at the
declared scale (0–28). Parse `"1.00".parse::<ic_db::Decimal>()` or use
`Decimal::try_new(mantissa, scale)`. Equivalent values such as 1.0 and 1.00 have
the same equality, hash and index key. Writes refuse excess precision or
coefficient overflow; they never round. Inspect `DecimalRow` with `db schema`.
Decimal sums and averages use the exact arithmetic and result-scale contracts
described above; storage admission never applies aggregate rounding.
Unit enums also support `#[set(item(is = "Status"), max_items = 3)]` and
`#[map(key(is = "Status"), value(item(prim = "Nat64")), max_items = 3)]`.
Their canonical variant-name order agrees with secondary indexes. Stored duplicate,
reversed or invalid variants refuse before collection construction. Inspect
`db schema EnumCollectionsRow` for an example. Payload-enum and collection
indexes, references inside collections and other named collection keys/elements remain work.
Schema values implement Serde by default. Endpoint arguments can use a bare
`ic_db::Ulid` (fixed 16-byte array in binary formats, canonical text in JSON).
Dates use signed epoch days, timestamps and durations use integer milliseconds,
decimals use exact decimal strings, and `U256` uses ethnum’s hex quantity string.
Floating-point inputs must be finite. Schema macros supply Serde for the
declared Rust values, including nested records and collections. Writes still
apply the declared database bounds.

### Inspect application types with IC Wire

Endpoint inspection belongs to the Canic adapter. Declare request and reply
fields there and convert to database types in the handler. For example, a
ULID-backed ID uses a 16-byte array, and a continuation uses
`canic::method::Bytes<{ ic_db::QueryCursor::MAX_ENCODED_BYTES }>`. Use
`Id::from_key` with the admitted key and `QueryCursor::from_bytes` on input.
The [pagination fixture](qualification/ic-db-wire-schema-probe/src/main.rs)
checks the binary contract and exercises the generated TypeScript client.

When upgrading, remove the `ic-db/wire` Cargo feature and the `wire` option on
`entity`, `record`, `enum_`, `newtype`, `list`, `set` and `map` declarations.
These options previously supplied endpoint metadata. Database declarations
continue to generate Serde implementations. Preserve public field order, enum
tags, scalar representations and bounds in the adapter’s request and reply types.

IC DB owns its fixed-width row codec. Store format v1 binds row codec v1 into a fresh schema fingerprint domain. Stores from earlier releases refuse at open with their backing intact. The named schema
grammar is version 2; earlier numbered contracts also refuse intact.
Generated schemas reuse immutable executable metadata. Opening still checks the
current manifest; explicit revision reads and write preparation validate only
the counters they need. Unrelated broken counters do not block ordinary row
reads or other entities' writes. No revision values are cached across calls.
The public source repository is [dragginzgame/ic-db](https://github.com/dragginzgame/ic-db).
The product crates use the [Toko Studios Network Licence](LICENSE.md).

M0 investigation has begun in the independent [qualification workspace](qualification/README.md).
Its synchronous write-rollback probe passes in PocketIC with published IC Storage.
This supports the no-WAL candidate; it does not qualify the complete product.
The resumable grouped-sum probe also passes: it completes on unchanged input and
explicitly invalidates under intervening writes. Completion under real traffic
is not guaranteed under the accepted initial contract.
The identified maintenance probe now covers interrupted copying, changed-code
refusal, cutover and cancellation. These remain small fixtures, not a product engine.
The final-state batch probe covers unique-value exchanges, reference existence
and indexed restricted deletion without a durable staging layer.
The bounded-read probe covers order admission, sparse pages, actual reply-byte
limits, ordered DISTINCT and the accepted live-pagination duplicate/omission behavior.
`make m0-contracts` checks candidate exact numeric keys, schema identity sensitivity,
SHA-256 fingerprints, bounded recursive row decoding and projection/DISTINCT/grouping
composition natively. It does not qualify product codecs or measure Wasm cost.

The [current delivery status](docs/design/ic-db-system-design.md#9-delivery-and-deletion-gates)
separates delivered M1–M3 capabilities from remaining qualification and integration
work. Run `make m2-sqlite-reference` for native comparisons and `make m2-query-matrix` for installed IC DB results and instruction costs.
Broader workload budgets remain outstanding.

The authoring comparison is complete. M1 keeps the familiar attribute-owned
entity/record declarations with empty struct bodies; alternatives may be explored
later. For a real executable declaration and write/reopen journey, see
[the record tests](crates/ic-db/tests/records.rs) and
[the CLI fixture](qualification/ic-db-m1-records-canister/src/lib.rs).
Run `make m1-records` for their focused native and Wasm checks.

## Share an attached database across helpers

The host creates or opens the database once, wraps it in `DatabaseSession::new(db)`,
and supplies a clone through its application accessor. For example, with a
host-provided `session()` and a friendship entity indexed by owner and peer:

```rust
fn find(owner: u64, peer: u64) -> Result<Option<Friendship>, ic_db::Error> {
    session().read()?.query::<Friendship>()
        .eq(Friendship::OWNER, owner)
        .eq(Friendship::PEER, peer)
        .try_one()
}
```

The returned row is owned. An outer helper can hold a session across this call
and then call `outer.commit(batch)?`. If you bind a read guard to a variable,
drop it before committing. Keep handles within one synchronous execution and
reacquire from the host after an `await`. [Native fixture example](crates/ic-db/tests/sessions.rs)

## Observe database operations

Enable the `metrics` feature on `ic-db`. Standalone programs can read
`ic_db::metrics::snapshot()` directly. All database handles in the canister
share the recorder. Each field is an IC Metrics measurement counter with a
saturating `.total()` and a `.total_overflowed()` flag.

A Canic adapter can attach its own recorder
during initialization, before the first database operation:

```rust
use canic::metrics::store;
use ic_db::metrics::{self, MetricsStorage, StorageConflict};

struct DatabaseSource;
impl store::Source for DatabaseSource {
    type Storage = MetricsStorage;
}

fn initialize() -> Result<(), StorageConflict> {
    metrics::initialize_with_metrics(store::open::<DatabaseSource>())
}
```

The adapter can read `store::get::<DatabaseSource>()` and report its
`.snapshot()`. Reattaching the same recorder preserves its counters. A second
recorder is refused once recording begins.

- Synchronous fluent terminals count calls and returned errors. Successful
  terminals contribute candidates examined, rows fetched, results returned
  and encoded result bytes. A scalar count returns one value, even when it
  counts thousands of rows. Direct key lookups and maintenance are outside
  these totals.
- Commits count batch submissions and returned failures. Retained aggregate
  starts and resumes have their own call and failure counters. Their cumulative
  progress is available on the job itself.
- Counters live in heap memory. On the IC, observations inside a query call
  are visible during that execution and discarded afterward. A trapped update
  rolls back its counters. Upgrades start a fresh recorder. Use host or replica
  telemetry for query traffic across messages. Encoded result bytes measure
  DB output size; stable allocation and live entity cardinality have their
  own storage measurements.

### Read operational logs

Enable the independent `ic-db/logging` feature for bounded failure diagnostics.
A standalone database records returned fluent query, commit and retained-job
start/resume errors. Use `ic_db::logging::page(None)` for the newest eight
entries and pass `next_before` to read older entries. The recorder retains up
to 128 entries within an 8 KiB text budget. Entries contain only the timestamp,
severity, operation source and a fixed error description. Successful operations
are counted by the separate metrics feature.

A Canic adapter with `canic/logging` enabled can forward the same events to
its own operator log. During install and after upgrade, initialize the host
logger and select it once, before the first DB failure:

```rust
fn initialize_logging() -> Result<(), ic_db::logging::AlreadyInitialized> {
    canic::logging::initialize();
    ic_db::logging::initialize_with_logger(canic::logging::record)
}
```

Read forwarded entries through the host. Both destinations use incarnation-local
heap memory. A failure returned during an update can leave a diagnostic when the
message commits. A query message discards its entries on return, and a trap
rolls back entries produced in that execution.

## Test an application database on the host

Enable the `test-support` feature on the application’s `ic-db` dev-dependency.
`ic_db::testing::Fixture::new("app.profiles.v1")` allocates empty storage.
Call `fixture.create(schema.clone(), incarnation)?` to get a database for normal
synchronous reads and writes. Drop that handle, then call `fixture.open(schema)?`
to check that a fresh runtime can open the same bytes. Both calls return the
original IC DB errors. For a test of your own IC Storage allocation setup, pass
its lease-opening function to `Fixture::with_allocation`.
[Runnable example](crates/ic-db/src/testing/fixture.rs)

## Schema authoring rules

Begin each module or example that declares IC DB schema types with
`use ic_db::design::prelude::*;` in its import block. Write attributes such as
`#[canister]`, `#[store(...)]`, `#[entity(...)]` and `#[record(...)]` without
a crate prefix. Import query, write and host APIs separately when needed.
Modules that only consume an existing schema can import the types they use.

In `#[entity(...)]`, put the store and primary key before the field list.
When using `timestamps`, write it as the next entity option on its own line
immediately after the closing `),` of `fields(...)`. This is a formatting
convention. The macro accepts entity options in any order.

Give an entity an optional `namespace = "Generator"` alongside its store. A
`Bookmark` declaration then has the store-local identity `Generator.Bookmark`.
Omit the option for a root entity such as `Bookmark`. The optional `name`
overrides the local entity name. Each component must be nonempty and free of
dots, and the full name including the separator must fit in 64 UTF-8 bytes.

Use a singular domain name for both the Rust module (`generator`) and the
schema namespace (`Generator`). Name the Rust type for the entity within that
domain. For `Generator.Bookmark`, declare `Bookmark` and expose it as
`generator::Bookmark`. When a caller uses two types named `Bookmark`, qualify
them with their module paths. For a hard cut from `GeneratorBookmark`, update
callers to the new path and remove the old spelling.

Group declarations by the domain that owns them. Usually the first domain
module under the model root supplies the namespace by convention. Both
`model/generator/bookmark.rs` and `model/generator/other/rule.rs` would
declare `namespace = "Generator"`. Moving files preserves identity when the
declared names stay the same. Use the qualified name in Explorer and other
name-based lookups. Typed queries and relations continue to use the Rust type.
Adding or changing a namespace on an existing entity requires the same explicit
transition as renaming it. The [schema-owner fixture](qualification/ic-db-schema-owner-producer/src/model/mod.rs)
declares a relation between two namespaces in one store.

A strong `references(entity = "Holding")` requires both entities to belong
to the same store. For a historical ID, declare
`references(entity = "Holding", weak)`. A weak reference may target another
store on the **same canister**. The Rust target type supplies its store,
qualified entity name and scalar primary-key type. Writes retain the ID even
if the target never existed or has since been deleted. No reverse index or
target read is required. Choose non-reused IDs when retaining history.

Weak references support required and optional scalar IDs, bounded lists of IDs,
and a direct scalar member of a record or a bounded list of records. For the
last form use `references(member = "holding_id", entity = "Holding", weak)`
on the enclosing entity field. A compound target key and a remote canister
instance are outside this contract. Weak annotations alone can be added to
existing fields without migrating rows. Converting an existing strong
reference changes the stored integrity contract and requires a transition.

Use the `_id` suffix for a scalar field that stores another entity’s ID,
including an optional field or an embedded record member. Name it for the
relationship, for example `parent_id` or `owner_id`. For `Details.parent_id`,
write `references(member = "parent_id", entity = "Parent")` and use
`details.parent_id` as the index path. IC DB resolves the declared name exactly.

## Build a shared schema in its owning crate

The schema library owns the declarations, host build and generated assembly.
In its package-root `build.rs`:

```rust
ic_db::build_schema!(model);
```

In the schema library’s `Cargo.toml`:

```toml
[dependencies]
ic-db.workspace = true

[build-dependencies]
ic-db = { workspace = true, features = ["build"] }
```

In its `src/lib.rs`:

```rust
mod model;
pub use model::*;

ic_db::include_schema!();
```

In `src/model.rs`, name the owner of each allocation and entity:

```rust
use ic_db::design::prelude::*;

#[canister]
pub struct Hub {}

#[store(canister = Hub, key = "app.accounts.v1")]
pub struct Accounts {}

#[entity(store = Accounts, pk(field = "id"),
    fields(field(name = "id", value(item(prim = "Nat64")))))]
pub struct User {}
```

The compiler resolves both links through ordinary Rust paths. The host imports
`Hub` and `ic_db::CompiledCanister`. Each entry in `Hub::STORES` provides
`store.key` for the IC Storage lease and `(store.schema)()` for
`Database::create` or `Database::open`. A caller needing just the accounts
schema can use `Accounts::compiled()`. Each store validates references and
computes its own fingerprint. The generic bound
`E: Entity<Store: Store<Canister = C>>` restricts a host API to entities of
canister `C`. The host can mount the roster once with `CanisterSession::<Hub>::try_attach`.
Its callback receives each declared store and returns the corresponding admitted
`DatabaseSession`. Propagate attachment failure as a lifecycle trap during installation.

### Mount an application-owned schema on host leases

The application and its schema crate select the same IC DB version. The host admits stable keys and
grants an exclusive IC Storage lease for each key. On install it also supplies a fresh nonzero
16-byte incarnation for each store. Both sides must agree on the IC Storage lease type.
With a Canic host, allocation grants and incarnation policy belong in the host.

Call `CanisterSession::<Hub>::try_attach` from the application. For each descriptor, request
the lease for `store.key` and evaluate `(store.schema)()`. On install, pass the lease, schema and
incarnation to `Database::create`. On upgrade, pass the lease and schema to `Database::open`.
Wrap each admitted database in `DatabaseSession::new` and retain the returned canister session
only after the full roster succeeds. Propagate a missing lease or schema refusal. A lifecycle
trap rolls back earlier creates in the same IC message.

Run the [application mount example](qualification/ic-db-schema-owner-consumer/examples/application_mount/main.rs)
from the repository root. It inserts an audit event, drops the session, and reads it back by
both primary key and unique revision index after reopening. The [fixture host](qualification/ic-db-schema-owner-consumer/examples/application_mount/host.rs)
uses IC Storage directly.

```sh
cargo run --locked --manifest-path qualification/Cargo.toml -p ic-db-schema-owner-consumer --example application_mount
```

Application operations then take one canister session:

```rust
use directory::model::{Hub, User};
use ic_db::{CanisterSession, Error};

fn user(db: &CanisterSession<Hub>, id: u64) -> Result<Option<User>, Error> {
    db.get::<User>(id)
}
```

`db.query::<User>()` and `db.insert(&user)` select the same store. A query for
another canister’s entity fails to compile. Group dependent writes with
`db.batch()`. Rust infers the store from the entity types and rejects a second
store in the same batch.

```rust
use directory::model::{Hub, User};
use ic_db::{CanisterSession, Error};

fn register_pair(db: &CanisterSession<Hub>, first: &User, second: &User) -> Result<(), Error> {
    let mut batch = db.batch();
    batch.insert(first)?;
    batch.insert(second)?;
    batch.commit()
}
```

Use `Id<E>` in application signatures when two entities share a primitive key type.
`row.id()` produces the branded ID. Both `db.get(row.id())` and
`db.delete(row.id())` infer its entity. Deleting an absent key succeeds without
advancing the entity revision. A surviving reference still prevents deletion.

Use `let stored = db.upsert(&row)?;` when a full entity with a known primary key may be new or already stored. The database assigns managed timestamps on insertion, preserves creation time on update, and preserves update time when the application fields are identical. The supplied row must encode successfully. Upsert does not generate a missing key or apply insert defaults. A secondary unique key owned by another row returns `Error::UniqueViolation`. For an atomic group, queue `batch.upsert(&row)?;` alongside the other writes.

For an insert with defaults, use `db.insert_input(input)?`. Use `db.replace(&row)?` when a missing row should return `Error::Missing`.
The session captures the operation time. A replacement that changes no fields
preserves the stored update time. Use `db.batch()` to group managed writes under one timestamp.
Prepared changes become visible together when the store accepts the commit.

When a caller needs one written row, select it at commit by entity and primary key:

```rust
batch.replace(&project)?;
batch.replace(&receipt)?;
let stored = batch.commit_returning(project.id())?;
```

Import `ic_db::Entity` for `project.id()`, or use
`batch.commit_returning::<Project>(project.id)` with the raw key.
The result includes the stored managed timestamps. Selecting a deletion or a row
outside the batch returns `Error::Missing` before any changes are applied.

When moving declarations into a shared
library, remove the former consumer-side generation and its build dependencies.

The [schema build script](qualification/ic-db-m1-records-schema/build.rs),
[schema library](qualification/ic-db-m1-records-schema/src/lib.rs) and
[records canister manifest](qualification/ic-db-m1-records-canister/Cargo.toml)
show the working arrangement. `make schema-build-check` checks ownership in CI.

## Build a canister-local schema

Keep the declarations in `src/schema.rs` or `src/schema/mod.rs`. In a workspace
that already declares its `ic-db` dependency, configure the canister package with:

```toml
[dependencies]
ic-db.workspace = true

[build-dependencies]
ic-db = { workspace = true, features = ["build"] }
```

In the package-root `build.rs`:

```rust
ic_db::build_schema!(schema);
```

If the script already has a `main`, use `ic_db::build_schema!(schema => build_db_schema);`
at module scope and call `build_db_schema()?` from that function.

In `src/lib.rs`, declare the same module and include its validated assembly:

```rust
mod schema;
ic_db::include_schema!();
```

Call `YourStore::compiled()` on the declared store type, or use the canister’s
`CompiledCanister::STORES` roster to mount its stores.

Existing single-store build scripts can keep `build_schema!()` and their free
`compiled()` accessor. The same applies to `build_schema!(=> build_db_schema)`,
the explicit `src::schema` spelling and the colocated `self::schema` spelling.

## Inspect a compiled store schema

`Schema::describe(None)` returns all entities and named definitions in logical-name order.
To inspect one entity and its reachable types, pass its exact name. The store fingerprint
is the same for both selections. A missing entity returns `Error::UnknownEntity`.

```rust,ignore
let description = db.schema().describe(Some("Document"))?;
serde_json::to_writer(writer, &description)?;
let count = db.cardinality_by_name("Document")?;
```

The description can also be built directly from a compiled schema before opening a database.
Serde exports field bounds, defaults, managed timestamps, primary keys, references and index
components. Wrapped types retain their inner type. Checked types expose their primitive and
validation rule. Recursive links carry a logical name, with each reachable definition listed
once. A store admits up to 128 entities. Its entities can use any number of reachable named types within the schema fingerprint format’s 32-bit count.
Select one entity when an endpoint has a smaller response budget. The embedding application
owns response limits, authorization and transport. Counts read maintained metadata through
an admitted database handle.

### Browse rows locally

A host with a `CanisterSession` can read native pages by stable store key and qualified
entity name. Supply an allowlist from trusted application configuration on every call.
Each entity lists its visible top-level fields. Selecting a record or collection exposes
its contents. Include all primary-key components because the continuation carries the
last traversal position.

```rust,ignore
use ic_db::{BrowseEntity, BrowseStore};

let policy = [BrowseStore {
    key: "probe.audit.v1",
    entities: &[BrowseEntity { entity: "AuditEvent", fields: &["id", "revision"] }],
}];
let page = db.browse_page(&policy, "probe.audit.v1", "AuditEvent", None, 16, 4096)?;
for row in page.rows() {
    let values = row?;
    // Values correspond to page.columns() in canonical schema order.
}
```

For a single open `Database`, pass the entity allowlist directly. Both readers use
ordinary primary-key order and return the store fingerprint and an optional cursor.
The byte budget counts encoded visible fields and a four-byte omission bitmap per row.
Fields that do not fit are returned as `BrowseValue::Truncated`. Primary-key components
get priority, followed by other fields in canonical order. A budget below four bytes
is refused. Retrying the same position with a larger budget can show more fields.
Use `BrowseFrom::Key(&parts)` for an exact lookup, with every typed primary-key component
in declaration order. A missing key returns an empty page.

To browse installed data, the consumer supplies its existing database handle, a caller
guard, a trusted exposure policy, optional tighter limits, and a host page with a
signed transport and the matching compiled store catalog. The host chooses its agent
and canister. The [Explorer integration guide](crates/ic-db-explorer/README.md#data-view-and-host-transport)
describes the callback and local fixture adapter. The separate opt-in remote browse
mount is tracked in [Canic #166](https://github.com/dragginzgame/canic/issues/166).

## Database console

```sh
make m0-setup   # once: explicitly prepare the local PocketIC server
make db        # install/update the binary; does not start the console
db             # open the console
```

At the `db>` prompt, use `entities`, `schema`, `status`, `query Entry --limit 3`,
`query Entry --min 40 --select id,amount`, `help` or `quit`.
For one command, try:

```sh
db entities
db entities --json
db schema Document --json
db schema --json > schema.json
db query Entry --category 1 --order-by id --desc --select id,amount
db query Entry --min 100 --work 2
db query Document --entry-id 1 --order-by score
db query Document --select id
db query Entry --order-by amount --desc --limit 2 --select id,amount
db query Entry --order-by category:asc,amount:desc --limit 3 --select id,amount
db query Entry --order-by category:desc --select category --distinct --limit 1
db migration-demo
db query --help
```

`schema --json` writes one JSON document to stdout for a single invocation;
failures use stderr and a nonzero exit status. Entity selection includes its
reachable named types, while `schema_fingerprint` identifies the whole schema.
The `source` is `local_fixture`. Types and `info` contain the same display text
as the tables; this output is not a schema import format or remote API contract.

Each database call reports query/update kind, local call duration to two decimal
places and cycles charged below the command's results. JSON and failed-command
statistics use stderr. Cycles are the canister's observed balance
decrease, not an instruction-based estimate; compact millions also show the exact
integer. Queries in this fixture can charge zero cycles while still doing work.
Durations exclude simulator startup, fixture installation/seeding and balance
sampling. Start `db` once and enter several commands to reuse that setup.
Aggregates and migrations show each constituent database call separately.

For repeated commands, launch `db` without arguments. Wait for `db>`, then enter
`count Document`, `query Entry` or `aggregate Entry --select count --work 2`.
The same temporary canister stays open until `quit` or end of input, with a
one-hour total command limit for a server started by the console.
Use ↑/↓ to recall commands and ←/→ to edit them. Ctrl-C clears the current
input; Ctrl-D on an empty line exits. History retains the last 100 commands in
this session only. Interactive input accepts one command at a time; piped stdin
continues to accept multiple command lines.

`Entry` is the default entity. Copy the returned hexadecimal cursor into `--after`
with the same entity, filters, order and projection. The old `--after ID` syntax
is retired. Limits may change: `--limit` bounds returned rows (1–32), `--work`
bounds examined candidates (1–512). IC DB applies its output bound automatically. An empty page can still have a next cursor. `--order-by` uses a complete
ordered path or the bounded complete sort above; `--desc` reverses the whole order.
Each field accepts `:asc` or `:desc`; omitted directions and the implicit primary
tie-breaker are ascending. The fluent equivalent is
`.order_asc(Entry::CATEGORY).order_desc(Entry::AMOUNT)`.
Installation defaults to `~/.local/bin/db`; keep `~/.local/bin` on `PATH`.
The [CLI crate](crates/ic-db-cli/Cargo.toml) ships the `db` binary and owns the shared fixture types.
Cargo installs the binary alone. Database commands also require the matching fixture Wasm at
`<install-prefix>/share/ic-db/m1/records.wasm` and a prepared PocketIC server.
Set `IC_TESTKIT_POCKET_IC_URL` to use an existing server. For the complete local setup use `make m0-setup` and `make db` from the matching checkout.
Override the prefix with `make db DB_INSTALL_PREFIX=/your/prefix`.

The current console reads an explicitly labelled, temporary M1 database with six
`Entry` rows, three `DecimalRow` samples, one record each for `Document`, `WideNumbers`, `BinaryObject`, `NarrowNumbers` and `IdentityRow`,
and an empty `OptionalLink` entity showing an optional self-reference,
running in local PocketIC. Each session starts fresh and is discarded on exit.
`db entities` lists declared entity names alphabetically with a **Columns** count.
The count includes the primary key and optional fields; nested fields are not
expanded. `--json` emits an array of `{ "name": "Entry", "columns": 3 }` objects
to stdout, with call statistics on stderr.
It uses the current local fixture's schema, including entities beyond the demo
query roster. `db count ENTITY` supports every listed entity and reads its
maintained metadata; an empty entity returns zero. For example, `db count SetRow`.
Main help alphabetizes commands, uses terminal colours (respecting `NO_COLOR`) and keeps
redirected output plain; detailed options remain under each command's `--help`.
`db schema` presents generated fields and indexes in bordered tables, with the
primary key first and separate Type, Optional and Info columns. Info contains
byte/item/entry limits, including list-element bounds; type names stay uncluttered. The CLI
uses `ic-host-text`, as IcyDB's describe renderer did. `db status` contains the
full manifest fingerprint, incarnation, Entry revision and physical pages.
Use `db schema EnumRow` or `db schema Document` to select one exact declared
entity name. Only its reachable named types are included; recursive definitions
appear once and references retain their target names. Inside the console, use
`schema EnumRow`. Unknown names report an error; omit the name to see all entities.
`query` reads Entry, Document or DecimalRow through the fluent engine and displays the chosen
record shape, work counts and continuation cursor. Terminal layout belongs to
the CLI, not the runtime.
The fixture uses no production credentials. Broader
entity coverage remains required in the eventual product CLI;
Canic will own its endpoint integration. See [probe details](qualification/README.md).
The installed fixture lives under the prefix's `share/ic-db/m1`; PocketIC still
uses this checkout's explicitly prepared `.tools/testkit-server` server.

## Development

The [toolchain](rust-toolchain.toml) pins Rust and the [workspace manifest](Cargo.toml) pins Toko Tooling. Read [AGENTS.md](AGENTS.md)
and [TOKO-TOOLING.md](TOKO-TOOLING.md). Common scripts live in `vendor/toko-tooling/`;
upstream reference documentation stays upstream.

```sh
make install-tools
make tools-check
make toko-tooling-check
make clippy
make docs-check
```

`make help` lists the focused checks. `make ci` is the aggregate native library gate;
passing it does not qualify a database. The configured Linux and macOS CI jobs
run it on GitHub. These checks do not certify a production database.

CI uses explicit per-job and per-step time budgets. Five successful main runs
reviewed on 2026-11-17 establish the current baseline (queue time excluded):

| Job | Observed maximum | Job budget | Tool setup / qualification budgets |
| --- | --- | --- | --- |
| Secrets | 7 seconds | 10 minutes | Scanner install 2 minutes; scan 2 minutes |
| Linux | 2m10s | 20 minutes | 5 / 5 minutes |
| Apple Silicon macOS | 3m18s | 25 minutes | 8 / 6 minutes |

Checkout is bounded to 2 minutes, compiler preparation to 3 minutes. Shorter
work-step limits leave time for failure status, artifact upload and cleanup before
the job deadline. Status records list step outcomes, their budgets and whether
sanitized setup excerpts are available; an interrupted setup process may not
finish collecting its excerpt. Upload/report steps are bounded too. Hard job
termination or runner loss cannot guarantee an artifact; GitHub's runner log
remains the fallback. These limits bound hangs, not successful-run performance.
The workflow runs native scaffold checks, not the separately selected PocketIC
release qualification. Preserve this distinction when revisiting the budgets.

Timing sources: [run 48](https://github.com/dragginzgame/ic-db/actions/runs/43975586559),
[run 46](https://github.com/dragginzgame/ic-db/actions/runs/43946175012),
[run 44](https://github.com/dragginzgame/ic-db/actions/runs/43933647974),
[run 41](https://github.com/dragginzgame/ic-db/actions/runs/43909172411),
[run 39](https://github.com/dragginzgame/ic-db/actions/runs/43893625554).
These predate the pending setup-diagnostic wrapper; retain headroom and reassess
after hosted runs of the changed workflow. GitHub documents
[step and job timeouts](https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-syntax#jobsjob_idstepstimeout-minutes).

Compiler, tool and scanner setup failures retain sanitized diagnostics for seven
days, linked from the job summary. The wrapper uses Toko Tooling’s core-Perl setup diagnostic helper before tool setup;
it preserves the original exit status and reports collection/upload failures
separately. It keeps a bounded output tail and at most ten selected attempt logs,
including hidden attempt directories, from the job-local tool/asset roots.
Symlinks, configs, binaries and environment dumps are excluded. Each excerpt is
limited to 32 KiB/100 lines, with oversized lines/logs explicitly omitted; total
retained text stays below 768 KiB. Known credential fields, token patterns, private
key blocks and sensitive environment values are removed before printing/upload.
Raw logs are never uploaded. No general guarantee can be made for arbitrary
unlabelled secrets in third-party output.

Run `perl scripts/tests/ci-setup.t` for the offline failure-path regression and
`actionlint .github/workflows/ci.yml` for workflow validation. These checks prove
local collection/status behavior, not hosted artifact upload or retrieval.

For tooling updates, change the exact Cargo pin, run
`make deps-update DEPENDENCY_PACKAGE=toko-tooling`, then
`make toko-tooling-preview` and `make toko-tooling-update`. Check the resulting
lock and snapshot together. `make install-hooks` enables the stock format hook.

Use `toko-cloc` for source counts, or `toko-cloc --manifest qualification/Cargo.toml`
for the experiments alone. Toko Tooling 0.43 replaces `make cloc`. Install its
checkout-selecting launcher once on your user PATH:

```sh
mkdir -p "$HOME/.local/bin"
install -m 755 vendor/toko-tooling/scripts/dev/toko-cloc "$HOME/.local/bin/toko-cloc"
```

Keep `~/.local/bin` on `PATH`; the launcher uses the current checkout's installed reporter.

IcyDB and Canic remain separate; there is no path dependency on either repository.

## Public releases

The **db** group versions `ic-db-macros`, `ic-db` and `ic-db-cli` together. The **explorer** group versions and publishes only `ic-db-explorer`. Each has a ledger under [releases/db](releases/db/CHANGELOG.md) or [releases/explorer](releases/explorer/CHANGELOG.md). The original unprefixed tags remain historical DB releases. New releases use annotated `db-vX.Y.Z` and `explorer-vX.Y.Z` tags.

From clean committed source, select a group explicitly. Omitting the group selects DB. The batch publishes the selected crates after source and tag delivery.

```sh
make RELEASE_GROUP=db release-patch
make RELEASE_GROUP=explorer release-patch
```

The Explorer manifest already selects initial version 0.1.0. Its first publication uses the verified annotated `explorer-v0.1.0` tag and `make RELEASE_GROUP=explorer publish`. Subsequent patch releases advance from that version. See the [Explorer package guide](crates/ic-db-explorer/README.md).

For a rehearsal use `make publish-check`. If an upload stops partway, inspect
the retained publication evidence and registry versions before publishing a
missing crate with `make publish PACKAGE=<crate-name>`. Creating the GitHub prerelease is a
separate delivery step after tag verification.

The release metadata editor is the explicitly prepared IC Build 0.84.1 tool.
Validation logs and the shared runner's recovery state remain local; generated
Wasm/server assets are not shipped as a portable production binary. Build the
fixture CLI from the source checkout with `make m0-setup` and `make db`.

### Validation scope and recovery

Development selects the affected check: docs use `make docs-check`, native engine
changes use the relevant Cargo test, and storage/upgrade changes select their
installed probe from the qualification guide. Release orchestration changes run
`make release-adapter-test`; CI includes it alongside the native checks. This is
consumer wiring qualification, not the upstream tooling test suite.

Tooling adoption checks the published snapshot against both Cargo locks with
`make toko-tooling-check`, admits prepared tools and exercises changed local
callers. Testkit adoption additionally runs the driver's focused Clippy and
server/terminal checks after explicit `make m0-setup`. Setup verifies the installed
simulator with Testkit or downloads it on a fresh installation. An invalid installed
binary fails verification. Launcher lifetime changes
select the ignored idle regression. These are development checks, not a release
or publication request. Generic Tooling and Testkit regression suites stay upstream.

The single product release includes the engine and macros. Their generated code,
fixture schemas, two Cargo locks and native/Wasm feature combinations make a
file-extension-based reduced release unsafe. Keep this complete selected roster
until narrower input/guarantee mappings are qualified. CLI-only development can
use focused checks; that does not make the release gate optional. Independent
performance/comparison workloads remain explicitly selected.

| Phase / owner | Actual checks and guarantees | Inputs / trigger |
| --- | --- | --- |
| Fresh admission / shared runner + local adapter | Clean source, branch/remote/public visibility, changelog and exact saved release intent | Every release and relevant recovery hook; no setup effects in preflight |
| Preparation / `release-setup` | Locked fetch for both workspaces; `install-tools`, `release-tools`, `m0-setup` | Once per validation attempt; failure withholds the validation gate |
| Native/target lint / `release-lint` | Root `clippy`; native Explorer server, driver and schema targets; qualification Wasm libraries; fault, maintenance-v2, maintenance-faults and retained-console features | Product, macro/generated schema and qualification source; both locks, compiler, flags and selected toolchain |
| Native contracts / shared logger | `tools-check`, `fmt-check`, `test` (engine/macros with build feature), `doc`, `docs-check`, `m0-contracts` (numeric keys, schema identity and application Wire contracts) | Each release; tools/source/docs and both workspace inputs |
| Installed M0 / fixture owners | `m0-core`: one artifact/session, entrypoints + rollback + batch + reads; separate `m0-aggregation` and `m0-maintenance` variants | Message boundaries, final-state constraints, pages, revision invalidation and interrupted migration; fixture source/features, server and compiler |
| Installed product / fixture owners | `m1-records-wasm`, `m1-commit-failures`, `m3-maintenance-wasm` (including `m3-jobs`), `m3-cli` | Generated types, product rollback, copy/cancel/publish/reclaim, retained jobs and CLI/terminal composition; exact built artifacts and native callers |
| Version/delivery / shared runner + IC Build | Both lockfiles and the version-specific macro-pin exception in one metadata transaction, exact source diff, commit/tag/remote verification | After successful validation, or the recorded metadata/delivery recovery phase; follow verified tag delivery with `make publish` |
| Hosted CI | Secret scan once; `make ci` on Linux x86-64 and Apple Silicon macOS | Main-branch pushes and pull requests; independent hosted evidence, not a reason to repeat that whole matrix locally |

Required stages execute once per attempt, fail fast, and retain raw logs plus
`timings.tsv` under `target/release-validation/<source>/validation.*`. Preparation
and locked validation have separate directories. An earlier pass is invalidated
before a new verification attempt; only complete success creates its source receipt.
Missing, changed or symlinked receipts refuse version preparation. Source and
destination checks still run after validation and at delivery boundaries.

If validation or evidence finalization fails, repair that failure first. This
adapter does not admit partial-stage reuse: retrying validation reruns preparation
and the complete roster, with a new log directory. Old logs are diagnostic evidence,
not permission to skip a stage. If no saved post-validation plan exists, retry the
original release command. After validation saved a plan, use `make release-resume
VERSION=X.Y.Z` for the exact attempt; metadata/delivery recovery repeats fresh
admission without running setup or database validation again. Changed source,
toolchain or validation configuration requires a fresh validation attempt, not
manual receipt editing. Uncertain pushes retain the shared runner's reconciliation
and remote identity checks.

`scripts/tests/release.t` has 63 passing assertions using the actual adapter,
shared logger, phase runner and Make recipes in a disposable repository. It checks
fail-fast, failure-log/timing retention, evidence-finalization failure, complete
retry, receipt refusal, source drift, all four M0 binaries, failed artifact builds
and native server/driver lint selection. The runner witness reaches a deliberately refusing
metadata owner, retains the `prepare` phase, and resumes it without setup or
validation. Changed visibility or a tampered receipt refuses that resume. Remote
observations, version selection, expensive leaves and metadata effects are
substituted; it creates no release commit/tag and forbids pushing. Generic runner
and metadata-transaction qualification remain with their shared owners.

Local Linux qualification on 2026-11-17 also ran all five installed tests from the
four M0 binaries through one real Testkit 0.109.0/PocketIC session, then through
four separate sessions. Both passed with the same retained pre-cutover Wasm
(`7c683c4f258c81e788399b9c8d01359d29e8c84b290d481a1af1f519cee12fe0`).

| Observation | Elapsed wall time | Scope |
| --- | ---: | --- |
| One server session / all four binaries | 8.71 s | Five installed tests; prepared tools and compiled driver |
| Four server sessions / one binary each | 20.49 s | Same five tests and retained Wasm; prepared tools and compiled driver |
| Runner fixture / complete validation through metadata refusal | 0.675 s | Three phases; expensive work and remote effects substituted |
| Runner fixture / metadata resume | 0.197 s | One phase; fresh admission, no setup or validation |

These are single local orchestration observations, not IC instruction/cycle
savings, cold-install measurements or whole-release speedups. Logs, timings,
artifact/lock identities and source observations are retained under
`qualification/target/evidence/release-flow/`; launcher evidence is under
`qualification/target/evidence/testkit/`. The initial sandbox startup refusal is
retained separately from the successful loopback-server runs. Hosted macOS
qualification remains CI-owned.

This closes the release-wiring qualification independently of the Storage port.
Release qualification builds fresh Wasm with the selected Storage supplier.
