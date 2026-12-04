# IC DB system design

IC DB implements persistent records, bounded fluent queries, resumable aggregates
and explicit whole-database maintenance. The CLI and Explorer exercise local
fixtures or compiled schemas. Canic owns remote endpoints and applications own
authorization. Production workload acceptance remains open.

Start with [delivery and open gates](#9-delivery-and-deletion-gates).
Sections 4–6 own the schema, read and write contracts. Section 7 distinguishes
accepted scope from implemented combinations. Sections 10 and 12 retain dated
measurements and research. Use [AGENTS.md](../../AGENTS.md) for release authority
and the restrictions on frozen IcyDB and read-only Canic research.

IC DB is an independent, multipurpose database experiment. Its fluent Rust API
supports bounded single-entity queries, grouping and DISTINCT. SQL, joins and
window functions are outside the product scope. Application code maps results
with Rust iterators. Evaluate predecessor features against an IC DB requirement
and account for work moved to callers. Keep accepted unfinished capabilities
until an explicit scope decision changes them.

Schema changes use compiled, versioned maintenance transitions; general runtime
DDL and online schema activation are excluded. The implemented commit path has
no database-owned ordinary-write WAL (write-ahead log), relying on synchronous
bounded batches and IC message rollback. Product Wasm probes cover instruction
exhaustion, backing-write traps and growth refusal for selected workloads.
Maintenance persists its own bounded, transformation-specific progress.

Resumable aggregation is required within explicit bounds. The broad schema
type surface is retained unless a concrete reason supports a deliberate cut.
Hours-long maintenance is acceptable; copy space is an accepted cost in a system
that scales across canisters. Efficiency is judged against comparable IcyDB work.

## 1. Product contract

An application should define structured records, write them consistently, query
through useful indexes under explicit resource bounds, and reopen them after a
supported executable upgrade. It should be possible to understand which bytes
are authoritative and why a failed operation cannot leave contradictory records
and indexes.

The database owns row semantics, index/constraint consistency, query results and
its supported persistence transitions. The application owns authorization,
identity issuance, business transactions, tenant routing and cross-canister
coordination. The Canic adapter owns all product endpoint exports, guards,
transport and lifecycle composition. IC DB supplies no endpoint generation or
registration; its Rust library remains usable directly without mounting endpoints.
Standalone applications can expose their own endpoints through Platform's generic
guard/decode/encode hooks without Canic. The seven qualification hosts demonstrate
this with bounded Wire frames and no Wire Endpoint dependency. This does not add
endpoint generation to database macros. `make m0-endpoints` qualifies raw admission
refusals and reply-encoding traps, including persistence across an outgoing call
and rollback of the later callback's writes.

The target is a useful bounded embedded database, not PostgreSQL completeness,
a distributed database, a general workflow engine or a memory-backend framework.
The intended reduction comes from simpler mechanisms and explicit exclusions,
while preserving broad, application-neutral database capabilities. Exact API and
stored-format compatibility are not promised; no IcyDB retirement is authorized.

### Application-neutral qualification and secondary compatibility

The primary design inputs are accepted database capabilities, IC execution and
storage constraints, and applicable IcyDB lessons. No application's current usage
defines the product's schema, architecture, capability ceiling or milestone order.

Use small synthetic schemas and workloads to exercise independent obligations:

| Workload family | Required evidence |
| --- | --- |
| Typed records and atomic writes | Key ownership, nested/optional values, indexes, uniqueness, references, final-state batches and unchanged reopen |
| Filtered, ordered enumeration | Compound/range access, residual predicates, projection, ties, sparse pages, byte/work bounds and live updates |
| DISTINCT and aggregates | Selected tuple equality, grouping, group filtering/order, empty input, high cardinality and bounded exact resumption |
| Schema evolution | Encoding/index changes, admission, identified transformations, cross-chunk constraints, recovery and allocation reuse |
| Composition and scale | Multiple unrelated schemas, entity/index counts, query shapes, mapping closures and separately mounted host adapters |

Vary data distributions and operation combinations, including rejected and
adversarial cases; no one fixture establishes generality. Small probes choose
mechanisms at M0. The delivered engine qualifies supported combinations in M1–M3.
Independent expected results and declared bounds are required. IcyDB's tests and
history provide further failure cases to rederive, not an automatic obligation
to restore every historical mechanism.

The private [Toko repository](https://github.com/dragginzgame/toko) on GitHub is a
tier-2 compatibility target: its application needs should be accounted for, but
they do not guide the architecture. Inspect it read-only at recorded revisions
when assessing coverage. Translate any gap into a generic capability or an
explicit application integration consequence; do not embed its business model,
copy its schema into the engine, or cut capabilities it does not happen to use.
Toko compatibility does not override the accepted SQL/join/window exclusions.
It is not a prerequisite for specifying generic capabilities or starting M1.

For the current `toko-new` signup experiment, the maintainer accepted a fresh
start for `user_hub` and `user_shard`. Fresh stores use the named `DisplayName`
and the hub’s `Pending`/`Ready` status. Migration from the earlier text-name
and boolean-ready layouts is outside this integration’s scope. Opening an
existing store still requires an exact schema match.

The deleted local Toko checkout was obsolete. Earlier conclusions drawn from it
are superseded and must be rechecked remotely before making compatibility claims.
Do not restore or consult that checkout. This source decision does not change the
independently selected Toko Tooling engineering baseline. No Toko modification,
publication or deployment is authorized.

## 2. Complexity budget and exclusion rules

Every subsystem must name its consumer or accepted product capability, one
authoritative owner, introduced state, failure it prevents and executable
acceptance witness. Each persisted
field needs a writer, reader, invariant and retirement rule. A cache must name
its invalidation owner and remain disposable.

Start without these inherited mechanisms:

- A universal core with mandatory model/view/ops/workflow/adapter layers.
- Separate mutable schema authorities for generated declarations and runtime use.
- Additional query frontends alongside the fluent Rust API.
- SQL parsing/binding/lowering, SQL command caches and text-result conventions.
- General runtime catalog editing and online schema activation.
- Ordinary-write WAL, replay and checkpoint machinery unless M0 proves a gap.
- Joins and window-function execution.
- General backend-neutral storage traits without a second required backend.
- A universal resumable-job interpreter for unrelated database operations.
- Automatic repair/reconciliation of unknown or obsolete persisted formats.
- Generic access-plan conversions, positional side arrays or repeated expression
  normalization unless their semantic or measured execution benefit is shown.
- Plan caches, exact-count acceleration, compiled constraint machines and broad
  generated adapter families as prerequisites for the first useful database.
- Multiple release groups, custom receipt frameworks or native tool packages
  before the corresponding product has a delivery requirement.

Distinguish feature deferrals from accepted enduring constraints: ordinary atomic
writes fit one synchronous message, schema changes use explicit maintenance, one
required storage supplier owns backing mechanics, and access is fluent-only with
no SQL frontend. Additions must preserve this advantage or explicitly justify
surrendering it. An accepted broad fluent capability is sufficient product need;
absence from a particular application is not a reason to cut it. Reintroduction of a mechanism requires
a concrete need and comparison with the simplest correct
alternative. Specialized execution is allowed when Wasm/instruction evidence
justifies it. Fewer lines alone do not justify slower execution or weaker guarantees.

## 3. Ownership and dependency direction

```mermaid
flowchart TD
    Author[Application declarations] --> Schema[Schema admission]
    Schema --> Catalog[Admitted schema contract]
    Typed[Fluent Rust API] --> Admit[Operation admission]
    Catalog --> Admit
    Admit --> Read[Bounded read plan and execution]
    Admit --> Write[Prepared write batch and commit]
    Read --> Storage[IC Storage collections]
    Write --> Storage
    Maintenance[Explicit maintenance transformation] --> Schema
    Maintenance --> Storage
    Host[Canic endpoint adapter] --> Typed
    App[Direct Rust caller] --> Typed
```

Arrows are responsibility boundaries, not a mandate for a crate per box. The
product has the `ic-db` runtime/facade with internal modules and a small
`ic-db-macros` procedural-macro crate, re-exported through `ic-db` so applications
use one public entry point. Do not recreate
separate core/model/schema/diagnostic packages without an actual boundary need.
The runtime depends on IC Storage, Platform Types and the scalar/hash libraries
selected in its manifest; it owns database semantics and durable codecs. The
independent [qualification workspace](../../qualification/Cargo.toml) owns private
Wasm fixtures and test drivers. The published [CLI crate](../../crates/ic-db-cli/Cargo.toml)
owns the native `db` executable and its fixture transport types. The fixture depends
on those types. Published crates build independently of the qualification workspace.
Explorer is an independently versioned browser crate. Canic owns application endpoints.

| Owner | Authoritative responsibility | Not its responsibility |
| --- | --- | --- |
| Admitted schema contract | Entity/field/index identities, types, layout and the selected format | Business ownership, competing generated/durable authorities |
| Row storage | Current records and their admitted encoding | Automatically accepting a changed Rust type |
| Index maintenance | Derived index entries consistent with committed records | Independent business facts or a separate schema authority |
| Read admission/execution | Bound semantics, access choice, resource limits and continuation | Caller authorization, background repair |
| Write admission/commit | Bounded mutation set and atomic row/index outcome | Cross-canister transactions or network calls |
| Maintenance | One selected source-to-target transformation and its recovery | Concurrent online DDL, generic background work scheduling |
| Canic adapter | Endpoints, guards, transport, lifecycle ordering and operational access | Query semantics or independent database state repair |

IC Storage owns allocation handles and collection/backing mechanics; IC DB owns
cross-record and cross-index invariants. The supplier boundary must be proved,
not inferred from the word "storage". Do not recreate Memory/Storage layers merely
to reproduce old package boundaries. Qualification borrows PocketIC's original
async client through Testkit with default features disabled; an explicitly
prepared command launcher owns the server process.
Instance deletion is explicit and best-effort, not a new IC DB lifecycle layer;
Build owns generic Wasm build mechanics. Choose their current published versions
when an experiment actually needs them, not speculative pins in this design.

Keep generic typed code at small boundaries: builders, codecs and result
conversion. Prefer shared concrete planning, traversal, grouping, distinct and
commit machinery, so each entity, closure type or fluent chain does not instantiate
another complete executor. Avoid encoding every fluent chain in nested executor
types. Ordinary application `.map()` closures should not specialize database
execution. Do not mandate boxing, a universal iterator or dynamic dispatch
everywhere. Reuse existing IcyDB performance lessons; specialization needs measured
Wasm/instruction value, not another speculative optimization framework.

### Session ownership

Application helpers can borrow a database directly or independently obtain a
`DatabaseSession` clone from their host. One attachment owns the storage lease.
A session query owns a handle and observes committed data at execution.
Explicit read-guard builders borrow their guard. A typed unique lookup uses a
generated named key with present components in declaration order and returns
an owned entity. The database owns this lookup. A store session takes one read
borrow and delegates to it, and a canister session selects the key’s declared
store. Session insert, replace and delete each submit one batch.
Changes that depend on each other share an explicit batch. A mounted canister session binds the batch to the store inferred from its entities. As in frozen IcyDB’s typed batch, generated inputs carry entity identity into preparation. The IC DB store type constrains every queued operation at compile time, and the existing store commit validates their combined final state. A batch takes
exclusive access only for the commit. A caller can select one insert or replacement
by entity and primary key with `commit_returning`. Preparation decodes that row
after managed-time assignment, including an unchanged replacement. Only success
of the entire batch releases the typed result. Frozen IcyDB `6d421e3` qualified
ordered batch after-images in `db/session/write/identity_pre_key_tests/mod.rs`.
Here the caller selects a single result and the store uses its prepared bytes.
A conflicting borrow
returns `BorrowConflict` before mutation. The last handle can return the database
to the host for maintenance. Frozen IcyDB `6d421e3` shared a store and request
root across sessions in `icydb-core/src/db/session/mod.rs`. IC DB keeps its
existing per-operation budgets. Like the predecessor’s `db/session/write/mod.rs`,
the session owns write ergonomics. Batch still owns validation and atomic mutation.
A host imposing cumulative accounting shares
one request allowance across helpers; it owns the request boundary and accessor. Database, fluent query,
maintenance and aggregate-job handles use IC Storage's target-default backing.
This follows the concrete backing used in frozen IcyDB `6d421e3`,
`db/schema/control_store/mod.rs`. Hosts still select named allocations at open.
Only installed fault probes substitute a backing to observe or interrupt supplier writes.

Native application tests can opt into `ic_db::testing::Fixture` with the
`test-support` feature. A named vector-backed allocation is retained across
database handles. Creation and reopen use ordinary schema admission and return
the engine’s errors. As in frozen IcyDB `6d421e3`’s
`db/diagnostics/memory_allocations/tests.rs`, rebuilding the runtime requires
fresh admission to the retained name. Installed probes own IC rollback and
upgrade qualification.

## 4. Schema and identity: challenge the persisted catalog

Keep the current attribute-owned entity/record declarations with empty struct
bodies. After reviewing the annotated-struct experiment, the maintainer selected
the existing style for readability. Alternative forms are optional future work.
Blanket source compatibility is not required. Macros generate the compiled contract,
typed field references and necessary codecs/accessors. They do not generate a
second schema authority or host endpoints. Review individual attributes against
their retained responsibility; this is not blanket source compatibility with
IcyDB's existing options or generated artifacts.

For fixed-width integers, the schema macro selects the Rust type, runtime field type and existing codec methods from one entry per kind. The runtime owns the durable bytes. This follows the separation between primitive conversion and outer framing in frozen IcyDB `6d421e3`, `db/data/structural_field/primitive.rs`.

Like frozen IcyDB `6d421e3` (`icydb-model-macros/src/node/schema_reference.rs`),
each entity exposes an uppercase associated constant for every authored field.
Application Rust uses `User::ID` and `User::NAME` across the existing fluent
methods. IC DB emits static logical names directly; the same admission path
validates fields supplied at runtime. The constants carry no ordinal or stored
identity. Field spellings that generate the same constant are rejected.

### Authoring and inspection contract

Keep field definitions inside the entity attribute. Latest maintainer direction:
do not require authors to allocate numeric field, entity, index or schema-key IDs.
Use resolved types and field paths, derive unambiguous names, and allow meaningful
explicit names where selection or stable identity needs them. Keep any compact
numeric physical handles internal. Record primary-key values are application data
and are unaffected by this authoring decision.

This supersedes the earlier acceptance of explicit entity/index IDs and is now
implemented for scalar entities. The default logical entity name is its Rust type
name; optional `name = "StableName"` preserves identity across source renames or
disambiguates types with the same short name. Rust module paths remain build-time
resolution metadata, so host and Wasm crate roots do not change stored identity.
Index names default to their ordered field names joined by a comma, for example
`"amount,id"`; optional `name = "by_amount"` overrides that identity. Names are
1–64 UTF-8 bytes. Longer derived names require an override. Two indexes on the
same fields require distinct names; uniqueness and membership remain part of each
index's complete contract. No numeric authoring ID syntax remains supported.

For a scalar reference inside a named record, the entity field declares the member and the target. Schema assembly resolves the complete member index and verifies the leaf type against the target primary key. The index already encodes absence at either the parent or the member, and the admitted fingerprint binds the field, target, selected index and indexed member path. Both commit and schema-copy validation read the reference from those index components. Target deletion seeks the same index under the usual batch bound. The frozen predecessor’s audit found that counting only successful lookups understated the work for repeated collection projections. IC DB’s direct scalar path yields at most one key per declaration per row and uses the existing final-state target set. [Frozen nested-relation audit](https://github.com/dragginzgame/icydb-legacy/blob/6d421e3601a3d71e42af23ea5fe6b168cb6ef2ac/docs/reports/investigations/nested-relation-integrity-recovery.md) [Installed comparison](../../qualification/measurements.md#embedded-scalar-references)

An entity can declare one scalar primary field or up to four ordered, required scalar fields. Compound keys also admit schema-defined unit enums and Timestamp. Components share the secondary-index encoding, including the canonical one-byte enum ordinal and eight-byte signed timestamp order. The concatenation orders rows lexicographically in declaration order. Four maximum-width Accounts occupy 252 bytes. Equalities on consecutive leading primary fields bound traversal to the matching tuple prefix. A range on the following component narrows both forward and reverse traversal inside it. A nonunique secondary key appends the complete owner, and all secondary values store the owner. The complete physical key and cursor position remain bounded at 512 bytes. The schema fingerprint frames the component names in order and binds each field's type. Scalar and pair fingerprints retain their existing framing.

A compound strong reference is declared on an unfiltered index with as many fields as the target key. All required source fields must match the target key in order and type. Its ordinary index supplies reverse lookups. Batch preparation checks target existence and surviving dependents against the final batch state. Component fields may separately reference a scalar entity.

Rekeying changes row identity. Schema copy rejects a changed primary field, type or order. For a populated scalar-key store, quiesce writes, export the source rows and inbound references with the old schema, construct an old-ID-to-new-pair mapping and check uniqueness. Import into fresh storage in dependency order or bounded final-state batches, remap each inbound reference, and verify counts and lookups before switching the application. Keep the source available for rollback and start new query continuations. IC DB has no automatic cross-store cutover or rekey operation. [Measured layouts](../../qualification/measurements.md#composite-primary-key-investigation)

References name their target Rust type. A top-level reference on the leading
primary field always uses the row key. An explicit reverse index selector on
that field is invalid. Other scalar references use an unfiltered secondary index
leading with the referencing path. Use `index = "name"` to select among multiple
eligible secondary indexes. A scalar primary key gives
an exact lookup. For a composite primary key, deletion seeks the parent prefix
and skips only complete row keys removed by the batch, up to the batch bound.
This preserves the predecessor’s distinction between dependents that share a
parent while eliminating secondary entries for these layouts.
[Frozen reverse-delete regressions](https://github.com/dragginzgame/icydb-legacy/blob/6d421e3601a3d71e42af23ea5fe6b168cb6ef2ac/crates/icydb-core/src/db/relation/reverse_index/tests/delete_validation.rs)

Missing or ambiguous paths refuse during macro expansion;
missing target declarations refuse schema admission. This does not create indexes
or authorize unbounded reverse scans. For example, `references(entity = "User")`
uses Rust resolution, including imports and `Self`.

An entity's store-local name is either bare or qualified by one explicit
namespace (`Namespace.Entity`). The entity handle, fingerprint, reference
target and inspection view all use this same spelling. A namespace adds no
storage allocation or transaction boundary. Rust module moves preserve this
identity. Qualifying an existing bare entity changes its identity and requires
a schema transition. An existing logical name of the form `A.B` can retain
its identity by declaring namespace `A` and local name `B`.

Strong references belong to a single store's atomic commit. Weak references
identify historical IDs across stores of the same canister. The schema owner
checks the Rust canister type and validates the source scalar against the
target's primary-key type at admission, including a direct member inside a
bounded list. Weak metadata carries the stable store key and qualified target
entity for inspection. It creates no reverse entries, opens no target store,
and contributes no bytes to the durable fingerprint. The bounded list values
remain ordinary stored data. Strong references continue to participate in
validation, migration and fingerprinting.

Full logical names define the contract. A const FNV-1a/32 of each name supplies
compact internal storage handles; admission rejects collisions among entities or
among one entity's indexes. Handles never substitute for full-name admission,
including reference targets. This avoids a durable assignment registry while
retaining the compact physical prefixes. The grammar is version 2; old numbered
contracts refuse intact. There is no automatic migration or data recreation.

Schema declarations use the design prelude as described in the [schema authoring rules](../guides/schema.md#schema-authoring-rules). The implemented scalar spelling is:

```rust
use ic_db::design::prelude::*;

#[entity(
    store = RecordsStore,
    pk(field = "id"),
    index(fields = ["amount", "id"]),
    fields(
        field(name = "id", value(item(prim = "Nat64"))),
        field(name = "category", value(item(prim = "Text", max_bytes = 64))),
        field(name = "amount", value(item(prim = "Nat64"))),
        field(name = "note", value(opt, item(prim = "Text", max_bytes = 512))),
        field(name = "published", value(item(prim = "Bool")))
    )
)]
pub struct Entry {}
```

`Entry` is synthetic application code, not an engine-owned entity. Its fields,
types, limits and index are example choices using the implemented attribute syntax.
Field names are the field identities within their owning entity or nested record;
duplicate names refuse. Authors supply no numeric field IDs. Canonical contracts
include the exact names, never declaration positions, inferred numeric identities
or a hidden assignment registry. Renaming a field changes the contract and requires
an explicit supported transition; do not silently infer a rename from similar
types or names. Reordering declarations is compatible only if the selected codec
preserves the stored layout. Entity/index authoring follows the name/path policy
above; existing numeric contracts remain identifiable and refuse intact.
References resolve to the target identity and complete key contract.
Codec, comparator and supplier versions remain part of the canonical contract;
an entity ID alone never authorizes reading changed bytes.

The disposable comparison compiled both styles with matching inspection and typed
keys; it did not establish codec correctness, constraint enforcement or Wasm savings.
It is retired following the maintainer's readability decision. Retain one authoring
path, without a mandatory second DTO or compatibility frontend. Attribute removal
is permitted when justified: tell the maintainer which attribute is removed, why,
and which behavior changes or moves elsewhere. Keeping the familiar declaration
style does not require importing IcyDB's generated runtime or endpoint machinery.
Generated Rust values still require write admission, including managed-field checks.

Maintainer clarification: retain IcyDB's two-stage schema path expansion and
host-side `ctor` registration for the richer schema graph. The first stage emits
typed Rust references and canonical path metadata; Rust resolves those references
rather than the procedural macro guessing module/import resolution. Constructors
collect the compiled schema nodes in the host build; the second stage validates
and seals the complete graph before generating the database artifacts. Registration
order must not determine schema identity or stored layout. Keep duplicate/missing
node and invalid-link checks, and keep this collection machinery out of deployed
Wasm. This is build-time authoring infrastructure, not a durable runtime catalog.
Adapt the frozen
[path and constructor emission](https://github.com/dragginzgame/icydb/blob/6d421e3601a3d71e42af23ea5fe6b168cb6ef2ac/crates/icydb-model-macros/src/node/traits.rs)
and [graph collection/sealing](https://github.com/dragginzgame/icydb/blob/6d421e3601a3d71e42af23ea5fe6b168cb6ef2ac/crates/icydb-model/src/build/mod.rs),
without importing endpoint generation or runtime schema reconciliation.
Rust resolution paths and durable schema identity remain distinct: map resolved
nodes to their declared schema names/identities under the compiled-contract rules.
The scalar entity slice now implements both stages. `Entity::declaration_path()` carries the
compiler-resolved declaration path; typed reference spelling such as
`references(entity = "Entry")` uses the target’s macro-private logical name and its derived
handle, independently of the target descriptor, so self/cyclic relationships do
not create recursive constant evaluation. Numeric target IDs are no longer accepted. The optional native-only `ic-db/build` feature collects nodes
using `ctor`. The registration helper expands to a constructor in a compiled
host build. Its private function pointer binds the authored type before the
linker macro expands. This keeps ctor’s platform diagnostics on generated code
with the editor’s default Cargo configuration. Generated fields and codecs are shared.
The private generator selects a module
subtree, validates it through the existing `Schema::new`, seals registration and
emits typed schema assembly with an expected fingerprint. The target compiler
resolves the emitted types. The target checks their fingerprint when the schema opens.
Canister-local and shared schema owners call `ic_db::build_schema!(module)` in the package-root build
script and `ic_db::include_schema!()` at the crate root. Existing single-store scripts using `build_schema!()` select `src/schema` and receive a free `compiled()` accessor from the same generator. The generator discovers the declarations in that tree and follows each entity's
typed store link and each store's typed canister link. This restores the
ownership invariant from IcyDB `6d421e3` (archived generated entity,
`docs/design/archive/0.61-entity-macro-cleanup/generated.rs`, lines 826–827).
A store has one IC Storage stable key and one validated entity schema.
A canister exports a roster of these keys and schema constructors. The host
attaches a session for each entry. Typed canister queries and single-row writes
select the session using the entity’s declared store. Legacy IcyDB `6d421e3`
resolved store paths through `icydb-core/src/db/registry/registry.rs`; the
compiled roster supplies the position directly here. Positions exist only in the
running executable. Explicit batches and reference checks belong to one store. Module
moves and re-exports preserve membership. References stay within their store;
named value types can be shared. These links add no bytes to the row or schema
fingerprint. The host owns grants, installation and reopen policy. The producer checks target
membership at compile time and checks the descriptor fingerprint at admission.
See the [single-tree producer and consumer proof](../../qualification/experiments/schema-owner/README.md).
Clones of an admitted `Schema` share one immutable entity roster and named-type graph.
Each clone carries the store fingerprint inline. Generated assembly validates the host/target fingerprint
once per thread, retains that immutable schema and returns clones. It never caches
database admission. The local M1 host also retains supplier runtime custody; each
call still opens a fresh database/collection lease and reads the current manifest.
Revisions are validated by operations that need them, as described below.

The M1 records schema library compiles the same declarations in its host build
script and target library. The Wasm canister imports its compiled schema. It exercises
a cross-module re-export and an optional self-reference with an unchanged golden
fingerprint. Native checks adapt IcyDB's order-independent assembly, duplicate
registration and late-registration cases; missing targets and unresolved Rust names
refuse. Wasm record/rollback/upgrade checks pass. The ctor dependency and collection
state are excluded on Wasm even if the build feature is selected. Workspace
`unsafe_code = deny` permits ctor's narrowly generated host internals; the runtime
and macro implementation crates retain `forbid(unsafe_code)`. No hand-written
unsafe code or extra product crate is added. Named record/payload-enum links now
participate through the same pipeline and bounded graph traversal described below.
This does not complete the broader type surface or prove composition growth costs.

| Generated or shared surface | Initial responsibility |
| --- | --- |
| Concrete entity and key types | Typed values; composite keys preserve declared component order; optional absence remains explicit |
| Typed field/index references | Construct admitted fluent operations; no specialization of the complete executor for each chain |
| One compiled descriptor | Stable identities, display names, types, bounds, keys, references, write ownership and semantic versions |
| Row/key codecs | Exact bounded encoding under that descriptor's contract; no lossy numeric coercion |
| Shared inspection | Project the compiled descriptor and separately report durable manifest admission/maintenance status |

Prefer one public macro emission contract through the `ic-db` facade; internal
host-build collection and target emission may remain separate stages. Do not require
separate user-facing schema-only/runtime import modes or generate insert/patch/replace helper
families before their distinct input contracts require them. This is a generated
surface choice, not removal of insert/update/delete or managed values. Defaults,
generated keys and timestamps must retain explicit ownership in write admission.
Canic endpoint definitions, guards and transport bindings stay outside these macros.

`db schema` must eventually show each entity's name and stable ID; field names,
types, optionality and bounds with units; ordered primary/index components,
uniqueness and supported predicates; reference targets; and declared default or
managed-field policies. The same response reports executable contract identity,
stored identity and admission/maintenance state. Display labels come from the
executable, not a separately editable durable catalog. On mismatch, label the
compiled description as unadmitted; do not claim it describes unknown stored
bytes or reconstruct a missing manifest. Inspection must remain bounded and use
the host's authorization policy. The current M1 console renders structured compiled
metadata from its local host; full deployed inspection remains implementation work.

M1 acceptance includes compile failures for duplicate field names/other identities, unknown index
fields, unsupported key types and contradictory declarations; round trips of
typed optional/nested values; identical descriptor meaning in typed access and
inspection; and refusal of field renames without an admitted transition. Other
source renames preserving explicit logical names reopen only when encoding/semantics
remain compatible.
The original native identity probe supports the sensitivity rules only. Product
macro/runtime integration has its own generated-schema, reopen and codec witnesses;
the probe is not a substitute for those checks.

### Compiled authority and durable admission

The deployment-defined starting contract creates an opportunity to avoid the
full persisted dynamic catalog, not merely to rewrite its reconciliation code.
The implemented path uses **a compiled canonical schema admitted against a minimal
durable format manifest**. Do not automatically
inherit IcyDB's accepted-snapshot architecture as a requirement of the new product.

The compiled schema owns the current executable's type and operation semantics.
The durable manifest identifies the database incarnation, admitted format/schema
identity and physical collection/layout identities needed to open its records.
The current v1 format uses live format `ICMF0001`, frozen-maintenance `ICMT0001`
and copy/retired `ICCP0001`. Each entity retains its 16-byte revision/count record. Schema admission computes a fresh fingerprint for the v1 row contract. Prior formats refuse intact, including in-progress maintenance.
The maintainer explicitly waived an old-format converter for this experimental
cut. There is no automatic reset, backfill or historical reader.
Its purpose is admission, not a second editable copy of the schema. Exact schema
identity must cover every behavior relevant to decoding and index consistency;
its definition cannot be just a source name or an unstable Rust hash.

Ordinary access opens only when executable and manifest are admitted together.
A missing/corrupt manifest is an error, never permission to reconstruct it from
generated types. A mismatched executable cannot reinterpret old bytes or silently
accept new declarations. Fresh initialization requires a proven fresh backing.
Typed accessors reference the admitted compiled contract; there is no recurring
proposal/reconciliation/candidate-publication pass on ordinary startup.

The store fingerprint uses SHA-256 with the domain prefix `ic-db:store-v1:compiled-schema:v1\0` over the bounded
canonical contract bytes. Retain the full 32-byte fingerprint in the minimal
manifest, without a second competing schema hash. The compiled schema producer
computes it; reopening compares the admitted identity before row decoding.
This identifies a contract, not an authorized caller or a checksum of every row.
Follow the shared hashing policy's approved SHA-256 default; do not use a Rust
type name, `DefaultHasher`, inferred field number or truncated digest as authority.

The canonical contract includes field names and type/size rules, ordered primary
and secondary key components, constraints, semantic versions and supplier-format
identity. Sort entity/index identities and field names canonically while preserving
key component order. Explicitly encode lengths and tags; reject duplicates and
dangling references before hashing. The native witness now covers primary-key
changes and an independent SHA-256 vector. Its small grammar is not the complete
product contract. The [schema implementation](../../crates/ic-db/src/schema.rs) defines the canonical bytes used to admit real stores.

IC DB owns durable row encoding and decoding, independently of transport formats.
Canic adapters own endpoint transport and inspection. Applications declare the fields exposed over an endpoint and convert validated values at the handler boundary. This preserves the host-owned transport principle from the frozen IcyDB `6d421e3` Wire trial. The engine and its schema macros supply Serde and durable codecs; neither registers transport schemas. Generate storage traversal in canonical
field-name order so names need not be repeated in each row; keep primary/index key
encoding separate because payload byte order does not establish index ordering.
A field rename still changes schema identity. Database admission enforces field
and whole-row bounds; codec changes require an explicit contract version and
supported transition. Public schema values also implement Serde for endpoints
and other application formats. This representation is independent of storage
admission. For example, a timestamp carries signed milliseconds to a serializer
while the row encoder writes eight little-endian bytes. ULID follows frozen
IcyDB `6d421e3`, `icydb-schema/src/atom/mod.rs`, for human-readable text and
uses a fixed binary array to match Toko’s existing endpoint adapter. Serde
decoding enforces intrinsic scalar invariants. Writes enforce field and row bounds.

The earlier fixed three-field Wire candidate probe checks literal bytes, absent/empty distinction,
integer extremes, UTF-8 byte bounds, schema-before-payload admission, truncation,
unknown framing, trailing bytes and four Wire work limits. It is native evidence
using Wire 0.22.1, not a production frame, generated codec, rich-type proof or Wasm
budget. Wire can accept noncanonical primitive encodings; never decode/re-encode
an external byte sequence to establish its original identity. These checks do
not detect every valid-value bit change or establish a row checksum policy.
That historical probe does not select Wire for product persistence. The current
small scalar codec belongs to IC DB; IC Storage owns backing collections.
Frozen IcyDB's
[persisted scalar codec](https://github.com/dragginzgame/icydb/blob/6d421e3601a3d71e42af23ea5fe6b168cb6ef2ac/crates/icydb-core/src/db/data/persisted_row/codec/scalar/mod.rs)
is the starting point for the current scalar implementation. Adapt its exact
little-endian payload writes, slice-to-array reads and strict boolean validation;
extend that approach to the already-supported 128-bit integers. Carry its
[exact-width regression cases](https://github.com/dragginzgame/icydb/blob/6d421e3601a3d71e42af23ea5fe6b168cb6ef2ac/crates/icydb-core/src/db/data/persisted_row/codec/scalar/tests.rs)
into generated-record tests here. The earlier
[storage-size investigation](https://github.com/dragginzgame/icydb/blob/6d421e3601a3d71e42af23ea5fe6b168cb6ef2ac/docs/design/0.257-typed-query-explain/0.257-storage-size.md)
explains why declared numeric widths belong to storage semantics rather than a
generic widened runtime representation.

Keep IC DB's sequential schema-selected rows: the compiled contract supplies
type, field order and scalar width. IcyDB's per-slot null/value envelope, slot
directory and generic value materialization are not required for this layout.
Query admission and row inspection resolve a field name to its position in the
same compiled field list. This retains the ownership rule from frozen IcyDB’s
`6d421e3` `db/schema/info/mod.rs::field_slot_index`. IC DB scans at most 16
field declarations and uses their positions directly.
Optional fields retain explicit presence; variable fields need u32 byte lengths
because this layout has no slot directory. Primary/index key ordering stays
separate from little-endian row payloads. No IcyDB or Wire dependency is added.
This removes the provisional varint/zigzag decoder, at the cost of larger small
integers: the three-Nat64 row `(42, 2, 7)` uses 24 payload bytes instead of 3.
Fixed-width decoding is a simplicity decision, not a measured cycle/Wasm saving.
Richer types must start from their relevant owned IcyDB codecs and qualify their
domain validation before admission; this increment does not implement them all.

### Compiled type graph and stored traversal

Use one finite compiled graph of named type definitions, not recursive expansion
of every nested definition. Include the reachable definitions once in canonical
name order; fields and enum variants also use exact UTF-8 name order. Fields are
scoped to their record, variants to their enum, and named types to their declared
schema namespace. Reject duplicate or unresolved symbols. References in this
graph are type links, distinct from enforced references to entity rows. Recursive
values remain supported through finite constructors such as optional/list fields
or an enum base case; reject required-value cycles with no finite constructor.
Value byte/node/depth and collection-count bounds remain independent of finite
schema-graph size. No runtime type registry or arbitrary-value interpreter follows
from this compiled metadata requirement.

| Contract component | Canonical content and storage consequence |
| --- | --- |
| Scalar or named scalar wrapper | Exact primitive kind/width, units/domain, codec/comparison/normalization versions and bounds; a wrapper's added rules are included rather than erased |
| Optional, list, set, map | Referenced component types, cardinality/count/byte bounds and comparison rules; absence is separate from empty; lists retain order |
| Record or tuple | Named record fields in canonical name order; tuple components in declared position order; recursively resolved component contracts |
| Enum | Variant names and payload contracts; derive compact row ordinals from canonical variant order, never Rust declaration positions |
| Field write policy | Authorable/managed ownership, required/optional behavior, typed literal default or versioned producer, normalization/validation policy and fixed inputs |
| Key, index, reference | Ordered field-name paths and directions, unique/present-only membership rules, target entity identity and full key contract, restricted-deletion semantics |

Names identify nested types and enum variants as well as fields; authors need no
numeric IDs for these. Entity/index authoring follows the name/path policy above. A name change
requires an admitted transition; ordinary source declaration reordering does not
change names or canonical order. A compact stored ordinal is a position within
an already admitted contract, not a separately persisted identity assignment.
Adding/removing/renaming an enum variant changes the contract even if some row
ordinals happen to stay the same. The earlier probe's numeric enum identities
were a candidate mechanism, not a shipped API; the current name-based witness
replaces it. No existing product attribute or retained data is removed.

The product now implements named records and unit/payload enums:

```rust
#[record(fields(field(name = "label", value(item(prim = "Text", max_bytes = 64)))))]
pub struct Details {}

#[enum_(
    variant(name = "Ready"),
    variant(name = "Data", value(item(is = "Details"))),
    variant(name = "Next", value(item(indirect, is = "Self")))
)]
pub struct Lifecycle {}
// In an entity's fields(...):
// field(name = "state", value(item(is = "Lifecycle")))
// field(name = "previous", value(opt, item(is = "Details")))
```

`name` overrides preserve logical identity across Rust source renames; Rust resolves
imported/qualified paths. The compiled link stores the exact logical name and a
function returning static metadata, which breaks recursive constant evaluation.
Function/static addresses are never durable identity. An iterative traversal visits
static nodes, coalesces equal definitions by name and refuses conflicting ones;
registration order cannot affect canonical bytes. Typed access reuses the exact immutable descriptor admitted by this store.
Other descriptors must match every reachable definition. Reopen always checks the durable fingerprint. Constructor collection remains host-only,
and no second mutable registration mechanism is added for named types.

Store admission follows the reachable graph without a separate named-type quota.
Each record admits up to 32 fields. Enums admit 64 variants and names admit 64 UTF-8 bytes. Nested records
may be empty. The graph must have a finite value for every type: optional edges,
unit variants, empty lists and finite payload alternatives provide base cases. A least-fixed-point
check follows required edges between records and enums and rejects cycles with no finite constructor. Scalar wrappers and empty collections supply base cases directly. A nonblank text type requires room for at least one byte and one Unicode scalar. `indirect` boxes a
named Rust value but does not change its stored representation or contract.

Typed encoding, decoding and borrowed stored-row inspection share a 32-level depth
limit, 256 structured-value visits across the whole row, and the entity’s row byte
limit (16 KiB by default, up to 128 KiB). Each entered record/enum/list/set/map counts once, including empty records, empty
lists and unit variants; absent optional values do not count. Scalars retain their existing byte
and field limits. Write exhaustion returns Limit during preparation; malformed or
over-budget stored values return Corrupt. Nested writes reuse one output buffer;
there is no buffer or generic owned value tree for each nested value. Records
encode canonical fields; enum bytes are a canonical ordinal followed by just the
selected payload, including explicit presence when that payload is optional.

The 128 KiB ceiling lets a single encoded row fit both a write batch and a full-row
query page. An inspection span holds two in-memory `u32` offsets, so a selected field
can follow a 64 KiB blob. Encoded field lengths already use `u32`. The effective row
bound is part of schema identity. The original 4096-byte bound retains its original
fingerprint representation for reopening existing stores. The [installed row-width
measurements](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#encoded-row-width) cover inserts, replacements,
point reads and trailing-field projections.

The provisional unit-only `Enum` trait/`EnumSchema` give way to one generated
`Value` codec boundary and finite metadata for both shapes. This trait is a small
typed codec interface, not IcyDB's materialized universal value representation.
Compiled schema v1 includes traversal limits and payload shapes in its named-types section.
The new hash domain changes scalar-only and named-type fingerprints alike.
No fallback decoder or migration is implied. `db schema` renders each reachable
record/enum/set/map definition once, using names for recursive links.

The local CLI supports `db schema ENTITY` (or `schema ENTITY` interactively),
selected by exact declared name. It displays fields, indexes, reference targets
and only reachable named definitions, once each even through recursion.
This retains IcyDB's describe-by-name outcome using the existing admitted metadata
and host-owned inspection projection. No catalog, database executor or generated
endpoint is added; production endpoints remain Canic's responsibility.

All-unit enums now support secondary indexes, including optional/boxed fields,
compound keys and sparse uniqueness. The component is the existing canonical
one-byte ordinal. The macro emits variants in canonical name order, so the Rust discriminant supplies the same ordinal for stored rows and index components. Decoding checks the ordinal against the declared variants. Optional presence keeps absence distinct from the first variant.
Query operands carry the complete enum definition and refuse another type,
changed alternatives or invalid ordinals. Declaration reorderings stay compatible.
Adding an index changes the admitted schema as usual; existing row codecs and
contracts without that index are unchanged. Indexed inspection still consumes
the shared structured-value budget. Any payload variant excludes the whole enum
from indexes, even when the selected value is a unit variant.

This carries forward the whole-definition capability and exact-identity lessons
from frozen IcyDB's `icydb-core/src/db/index/key/build/accepted_enum_tests.rs`
at `6d421e3`. It does not copy persisted catalog/type/variant IDs: the compiled
contract already fixes those meanings here. Native literal-byte, uniqueness-swap,
wrong-operand and corrupt-row/key witnesses accompany the Wasm index
rollback/reopen/upgrade probe. No attributes, durable metadata or extra execution
path are introduced; payload-enum ordering remains a separate decision.

Unit enums also serve as set elements and map keys using `item(is = "Status")`
and `key(is = "Status")`. Generated unit enums implement Rust ordering in the
same canonical variant-name order as their index components. The existing
collection count framing and ordinal codec are reused; enum keys consume the
shared structured-value budget. Transitive contract identity includes key types.
Payload enums, records and collections still refuse as collection keys/elements,
even if application code supplies a Rust ordering implementation.

Frozen IcyDB's `value/map.rs` and `value/tests.rs` at `6d421e3` establish canonical
map normalization and duplicate-key refusal. We retain that invariant at the
stored-byte boundary before a `BTreeMap`/`BTreeSet` can hide duplicates; caller-side
Rust collections still have their ordinary insertion semantics. This extends
the existing ordered decoder and named-type admission, without copying the
universal runtime-value comparator. No extra durable metadata, dependency or
collection executor is introduced. Existing admitted contracts keep their bytes;
new enum-keyed declarations have their own complete schema identity.

This adapts frozen IcyDB’s authoring and its duplicate-definition, malformed
payload, recursive graph/depth and exact-admission lessons (`6d421e3`,
`icydb-model/tests/composite_hooks.rs` and
`icydb-core/src/db/schema/enum_catalog/codec/tests.rs`). It does not copy catalog
publication, persisted variant assignments, per-slot framing or Wire conversion.
Independent bytes/hashes and native/Wasm boundary, rollback and reopen witnesses
qualify this implementation. Broader nested indexes, references nested inside collection elements, payload-enum/record/collection
keys and set elements, tuples and other retained types remain later increments.

Named value wrappers use the existing field codecs. `#[list(item(...), max_items = N)]`
defines a reusable ordered list, and `#[newtype(item(prim = "..."))]` defines a
distinct primitive-backed Rust tuple struct. Fields refer to either by
`value(item(is = "Type"))`. The compiled graph fingerprints the logical name
and complete inner definition, including bounds. Switching an existing field to
a wrapper requires an admitted transition even when its row bytes agree.
Wrappers add no row header or traversal charge of their own. The wrapped list
still consumes the ordinary collection, depth and node budgets.

Shared named values live in `ic_db::types` within the product crate. The library
owns reusable declarations; the compiled schema and codec own rule evaluation.
Adding a library value does not register it in every store. Rust resolves the
field path and the store includes reachable definitions. Application-specific
policies belong to the application’s schema crate. This follows frozen IcyDB’s
`icydb-model/src/base/types` at `6d421e3`, starting with one flat public module.
Legacy `num::DecimalRange` used a two-field record with
a cross-field ordering check. That contract requires record validation beyond
the scalar rules below.

#### Validation on named scalar newtypes

**Current local implementation.** `NonAnonymousPrincipal` wraps `Principal`.
Fields select it with `item(is = "NonAnonymousPrincipal")`. Application newtypes
over Principal can declare `validate(non_anonymous)`. The private inner value,
fallible construction, retained row checks and Wire decoding enforce the same
rule. The rule participates in the named-type fingerprint. There is one primitive
Principal codec and ordering.

**Checked text.** A named Text newtype can declare a conjunction of bounded rules. Every rule must pass. The schema author
chooses the rules and their literal parameters; IC DB owns their documented
meaning and evaluation. Application-specific decisions about the caller, time,
other rows or external state belong in ordinary application code or the existing
relational constraint machinery. Frozen IcyDB already drew this distinction.
Its model macros instantiated parameterized callbacks and collected diagnostics
through a visitor. Its durable schema used a closed set of typed operations and
explicitly excluded application callbacks. IC DB can reuse that division of
responsibility with its existing compiled schema and manifest.
[Legacy callback generation](https://github.com/dragginzgame/icydb-legacy/blob/6d421e3601a3d71e42af23ea5fe6b168cb6ef2ac/crates/icydb-model-macros/src/imp/validate.rs#L369)
and [legacy schema authority](https://github.com/dragginzgame/icydb-legacy/blob/6d421e3601a3d71e42af23ea5fe6b168cb6ef2ac/crates/icydb-schema/README.md).

A collection name can require at least one non-whitespace character and at most 50 Unicode scalar values.

```rust
#[newtype(
    item(prim = "Text", max_bytes = 200),
    validate(non_blank, max_chars = 50)
)]
pub struct CollectionName {}
```

This example chooses a 200-byte storage envelope so any sequence of 50 Unicode
scalars can fit. Confirm the intended byte envelope before porting an existing
field. Toko's check was `!s.trim().is_empty()`: `"  Game  "` retains its
spaces. Legacy's text length validator counted `chars()`. Thus 50 copies of
`é` occupy 100 UTF-8 bytes and pass the proposed limits. Combining marks count individually. Version one pins the Unicode White_Space code points in the evaluator.
[Toko declaration](https://github.com/dragginzgame/toko/blob/2f45ba1938f20e53ce0b8ddfffec4cccf6eb4df7/backend/src/design/src/app/collection/mod.rs#L40),
[Toko predicate](https://github.com/dragginzgame/toko/blob/2f45ba1938f20e53ce0b8ddfffec4cccf6eb4df7/backend/src/design/src/validator.rs)
and [legacy length units](https://github.com/dragginzgame/icydb-legacy/blob/6d421e3601a3d71e42af23ea5fe6b168cb6ef2ac/crates/icydb-model/src/base/validator/len/mod.rs#L29).

The compiled text descriptor records the byte bound, the non-blank flag and the optional character bound in fixed order. Reject duplicate or type-incompatible rules
at declaration time. Fingerprint their semantic versions and parameters in
canonical order. Reordering a conjunction keeps its identity; changing an
operand or a rule's meaning requires an admitted transition. Validate the full
target before publishing a migration. Preserve existing fingerprints for plain
wrappers. Each new supported rule extends the common evaluator over borrowed
scalar values. Generated code should supply only type conversion and static
descriptors. This avoids a separate executor per named type or rule combination.

Qualification should exercise the same value through construction, insert and
replace preparation, Serde/Wire decode, materialized reads, skipped projection
fields, map/set keys and applicable index paths. Invalid input fails before
publication; malformed retained values return `Corrupt` when inspected.
Metadata-only counts keep their existing integrity contract. For the text witness,
test multibyte boundaries, unchanged whitespace, reordering rules, tightening a
limit on populated data and a failed migration that preserves the source. Compare
Wasm growth for several types sharing the same rules before expanding the set.
Custom Rust callback registration and automatic normalization remain outside
this proposal.

Scalar newtypes use the primitive comparator and secondary-key encoding.
Borrowing a wrapper produces the inner scalar operand for fluent predicates and
index prefixes. Rust fields and record projections retain the nominal type.
Set elements and map keys use the same primitive order, retaining the wrapper
in the compiled schema. Sum and average accept newtypes over their supported
integer and Decimal inputs. A result record can select a primitive width or
Decimal scale, or preserve the exact input newtype when its primitive supports
the result. Named results use projection admission to check both logical name
and definition. A named Decimal average uses the source scale. The retained
job binds the declared result field type, including the wrapper name. Grouped and retained operations use the same rule.
Frozen IcyDB delegated newtype numeric conversion to the wrapped item
(`icydb-model-macros/src/imp/numeric_value.rs` at `6d421e3`). IC DB reads the
compiled primitive descriptor so exact accumulation needs no generated
conversion through Decimal. A required Timestamp newtype can carry either
managed-time role. Insert inputs construct the named type from the batch time;
replacement and maintenance use the existing fixed-width timestamp codec.
Primary and reference keys retain their existing admission rules. This adopts frozen IcyDB's named
list and distinct Rust wrapper ergonomics without its generated arithmetic or
normalization/validation visitors. Canic owns support for the added kind in
its remote inspection protocol.

Ordered lists are now implemented for entity/record fields and enum payloads:
`value(many, max_items = 3, item(prim = "Nat16"))` produces `Vec<u16>`;
`opt` wraps the list in `Option`, and `item(is = "Type")` selects named elements.
The list preserves order and duplicates; absence differs from an empty list.
Every list declares a maximum from 0 through 256, and all lists in one row share
a 256-item total. A list of empty records can be tiny in bytes yet expensive to
traverse, so item, structured-value, depth and byte limits are independent.
Counts are checked before element allocation or traversal in both typed decoding
and shared borrowed inspection. Encoding writes a u32 little-endian count followed
by the ordered element payloads into the existing single row buffer.

`many` is retained from frozen IcyDB's `icydb-model/tests/composite_hooks.rs`;
the checked reader and recursive list-bound lessons come from
`icydb-core/src/db/codec/reader/mod.rs` and
`icydb-core/src/db/schema/enum_catalog/codec/tests.rs` at `6d421e3`.
IC DB uses its own sequential codec and shared budget, without importing a
materialized universal list value, Wire encoding or durable catalog. Recursive
`Vec<Self>` edges need no Box and have an empty constructor. Direct inline lists
of lists and optional elements are not yet authored; named records can contain
further lists. List keys/indexes/references remain unimplemented.
No existing attribute is removed. The fixture's ListRow and ListNode expose these
shapes in `db schema`; native/Wasm probes cover exact bytes, shared bounds,
malformed stored elements, rollback and unchanged upgrade.

Named scalar sets now use `#[set(item(prim = "Int16"), max_items = 3)]` on an
empty struct and `value(item(is = "Scores"))` at its use sites. The generated
type is a tuple wrapper over `BTreeSet<T>`, retaining IcyDB's named set shape
(`icydb-model-macros/src/node/set.rs` at frozen `6d421e3`). Its stored count is a
u32 followed by elements in strictly increasing logical order: exact integer
order, false before true, exact text/blob byte order, and principal length then
significant bytes. This is not lexicographic order of little-endian row payloads.
The decoder checks each adjacent pair before inserting into the result; duplicate
or descending stored entries refuse as Corrupt. Application construction retains
normal `BTreeSet` behavior, including explicit insert's duplicate result. No
database normalizer or implicit transformation runs on keys.

All existing scalar families, primitive-backed newtypes and unit enums are supported; other named/container
elements await an explicit logical comparator. Sets are usable in entity/record fields, enum
payloads and lists through existing named links. Optional sets distinguish absence
from empty. Empty sets are finite constructors and consume one structured value;
their elements share the 256-item row total with lists, in addition to declared
0..256 counts, depth 32 and the declared row byte bound. Typed reads and borrowed inspection share
one strict ordered traversal; inspection retains only the preceding scalar or
borrowed slice. There is no new value tree, persistent catalog, index or crate.
This carries forward IcyDB's immutable-key lesson from
`icydb-model/tests/ui/collection_normalizers/immutable_keys.rs`; normalization
policies and set-member queries/indexes remain separate work. Independent golden
bytes/hashes and native/Wasm checks qualify ordering, mixed collection bounds,
refused corrupt writes, no-op revisions, late traps and upgrade/reopen.

Named maps now use `#[map(key(prim = "Int16"), value(opt, item(prim = "Text",
max_bytes = 4)), max_items = 3)]` on an empty struct. This generates a tuple
wrapper over `BTreeMap<i16, Option<String>>`; fields use the usual named path.
Retain IcyDB's `key(...)`/`value(...)` spelling, scalar-key and immutable-key rules
from `icydb-model-macros/src/node/map/mod.rs` and
`icydb-model/tests/ui/collection_normalizers/immutable_keys.rs` at `6d421e3`.
Key order is the same exact scalar/unit-enum order as sets. Values use ordinary scalar,
optional, bounded-list and named-type semantics, without an ordering requirement.
Keys cannot be optional or containers. Named keys admit unit enums and primitive-backed newtypes. Boxing
a unit enum preserves its logical order and stored contract.
Nested entity references, normalizers and map member indexes remain unimplemented.

Map bytes are a u32 entry count followed by ordered key/value pairs. One shared
set/map traversal rejects non-increasing keys before a Rust collection can erase
duplicate evidence; values do not participate in key identity. Missing keys,
present keys with absent values, and empty values remain distinct. Application
construction retains ordinary explicit `BTreeMap` insertion/replacement semantics.
Count admission precedes traversal/allocation. Each entry consumes one of the
row's 256 collection items; nested collections consume additional items. Empty
maps are finite constructors and count as one structured value. Recursive map
values need no Box; the existing explicit Box option also remains usable, unlike
IcyDB's old blanket indirect-map-value refusal. The compiled graph and shared
depth, node and entity byte limits establish the current boundary instead.

Borrowed inspection traverses values without materializing them and retains only
the preceding scalar key or borrowed slice. MapTree's Wasm witness checks the
exact depth/node boundaries with independently framed bytes. Native/Wasm probes
also qualify scalar key order, optional values, list/map shared counts, malformed
entries, incompatible reopen, unchanged refused writes, no-op revisions, late
traps and upgrade preservation. No new durable state, dependency, crate or
universal value representation is added.

Policy functions are identified by a declared semantic name/version and canonical
typed fixed inputs. Changed behavior requires a version change; hashing source
declarations cannot detect an unversioned function edit. Defaults/generators run
during write preparation only, never decode or reopen. Literal defaults are
type-checked and encoded under the field's selected storage contract. The graph
is executable metadata and hash input; the manifest still stores its fingerprint,
not a second editable catalog.

Stored records traverse canonical fields and write no per-row field names. Enums
write the admitted ordinal and that variant's payload; reject unknown ordinals or
payload mismatch. Sets/maps use strictly ordered canonical elements/keys under
the declared logical comparator, not lexicographic row-payload bytes. Validate
each decoded entry before insertion into a Rust map/set can silently overwrite
or deduplicate it. Input normalization precedes
uniqueness checks; normalization collisions refuse rather than select a winner.
This does not add member indexes, flattening or implicit nested-reference checking.

The native recursive-row witness covers canonical record/enum traversal, map/set
construction-order independence, list ordering, absent versus empty, and malformed
collection/variant refusal. Its fixed maximum is eight tree nodes, three levels,
three entries per collection and eight UTF-8 bytes per string. All-maximal values
must fit its separate 512-byte Wire payload envelope, 512 traversal visits and
64-KiB allocation allowance; that allowance is conservative accounting, not a
measured heap allocation. It is a handwritten fixture, not generated product code,
full type coverage, a selected product limit or a Wasm cost proof. Product macros
must prove the same traversal from authored declarations before first persistence.

A schema-changing executable must explicitly carry the supported source decoding
contract and the transformation to its target, or use a separately approved
export/import path. Old decoders are scoped to that maintenance operation, not
normal runtime fallbacks. They may retire only after their source data and
recovery obligations have been explicitly retired. Arbitrary historical readers
and generic runtime schema editing are not prerequisites.

Product admission and maintenance witnesses check incompatible-layout refusal
and recovery using explicit compiled source decoders. Each added transition must
preserve that obligation. Inspection exposes the compiled contract; it does
not require an editable runtime catalog. If this arrangement fails, identify the
missing invariant and reconsider its mechanism explicitly, without silently
restoring runtime DDL or implementing two permanent schema-authority modes.

Include logical entity/index identities and field names in the canonical contract;
the intended authoring surface no longer requires numeric entity/index IDs.
Field renames are contract changes; never infer identity from similar names. Permit
unambiguous ergonomic index names with explicit overrides rather than requiring
users to invent every name. The implemented canonical encoding and host allocation
contract below replace the historical tag/lineage pipeline.

Retain decimals, large integers, principals/accounts, enums, optional fields,
nested records, lists/maps/sets, composite keys, defaults and managed timestamps.
Current consumer types are experiment inputs, not the product ceiling. A cut needs
a concrete technical or product reason and an explicit decision. Attribute/API
spelling may change while useful semantics remain. Specify ranges, comparison,
text order, null/optional distinctions, default/timestamp behavior and codec limits
once for reads and writes. Retained types must not acquire lossy conversions.
Storing a collection does not imply arbitrary indexing/querying of its contents;
those operations and custom codecs still need explicit contracts.

The compact type-operation matrix distinguishes storage, equality, ordering, indexing,
grouping/distinct and aggregate inputs. Retention does not imply every operation
for every type. Cross-operation witnesses cover decimal equality versus uniqueness/
grouping, composite-key encoding versus comparison, set/map construction order,
enum rename/reorder identity and timestamp preservation during maintenance.
Supported operations must agree; this does not require a universal value engine.

The implemented scalar optional-unique contract requires explicit present-only index
membership. Multiple absent values are allowed and have no entry in that unique
index; present values use the same equality as comparisons and other indexes.
For composite unique keys every optional component needs that guard. An ambiguous
unguarded declaration refuses rather than silently choosing a null policy. The
compiled `present_only` option expresses the complete guard without SQL text;
ordinary non-unique indexes and
grouping/DISTINCT still retain absence under their own declared semantics.
The product now qualifies optional scalar composite membership and macro
diagnostics, including release/acquire, references and rollback. Nested membership
and arbitrary partial-index predicates remain separate work.
Application-specific naming, normalization and length policies are not built into
the engine; its declared type/comparison semantics remain shared and exact.

The following write policies retain useful IcyDB guarantees without requiring
its public structural mutation lane or SQL `DEFAULT` syntax:

| Input or operation | Selected contract; implementation status below |
| --- | --- |
| Explicit optional `None` | Store absence; never reinterpret it as omission or request a default |
| Insert omission | Resolve a declared default, otherwise optional absence; refuse a missing required value |
| Partial update omission | Preserve the current value; no implicit default reapplication |
| Whole-row update/replacement | Supply all authorable fields and preserve the selected primary key; missing-row behavior must be explicit, not an implicit generated-key insert |
| Database-generated identity | Allocate during bounded preparation, validate the final key before mutation, publish any persistent allocator change with the batch; return the assigned key/row; no gap-free or secret-ID promise |
| Managed timestamps | Capture one time per batch; insert sets declared creation/update roles; a semantic change preserves creation and sets update time; no-ops preserve both even with an earlier clock; reject regression on real changes and corrupt stored ordering on every path |
| Reopen and maintenance | Do not rerun defaults, key generation or timestamp assignment on decode; transformations preserve values unless their recorded identity explicitly authorizes a change |

Database-owned inputs must be structurally unauthorable or explicitly refused;
they cannot silently override managed policy. Default/generator outputs still
pass ordinary type, size, uniqueness and reference admission before mutation.
Version semantic changes to these policies in the compiled contract.

The 0.6 typed insert slice implements omission with `Entity::insert()` and
`Batch::insert_input`, returning the materialized entity before commit. One small
input per entity contains optional supplied fields; an optional stored field has
an outer omission marker, so explicit `None` remains distinct. Store and canister sessions also accept a single generated input via
`session.insert_input(Entity::insert()...)`. They return the materialized row
after the one-row batch commits. Managed time still comes from the host through
a timed batch. Frozen IcyDB `6d421e3`, `crates/icydb/src/db/session/write/mod.rs`,
also kept authored input distinct from the returned row. IC DB already has the
typed row during preparation and can return it directly. This construction
feeds existing encoding, constraints and commit logic. Fully specified inserts
and replacements remain available; there is no partial-update builder yet.
Literal defaults support signed/unsigned 8–128-bit integers, Bool, bounded Text
and Blob, including optional present defaults. Missing required inputs refuse.
Blob defaults use Rust byte strings (`default = b"\x00\xff"`); empty byte strings
are valid within a zero-byte field bound. Ordinary strings and byte arrays are
not coerced. The macro checks the literal's bytes and bound; compiled metadata
uses the existing owned Blob codec and default fingerprint trailer. A changed
default changes schema identity; no default runs on decoding or replacement.
Frozen IcyDB `6d421e3`, `docs/guides/schema-authoring.md#literal-diagnostics`,
documents a prior ambiguity between text and hex Blob defaults. IC DB retains
exact-byte admission without adopting that hex grammar or a literal parser shared
with SQL. This is a typed construction extension, not a sanitizer or policy engine.
Primary-key defaults, nested-record defaults and richer producers remain separate
increments, not retired capabilities.

Static literal metadata uses the owned scalar codec in a versioned schema-hash
trailer. Default-free contracts retain their fingerprints; changing a default
requires an admitted transition. No row layout, manifest field, journal or
dependency is added. Inspection shows defaults beside bounds in the Info column.
Native and real Wasm witnesses cover exact integer boundaries, explicit values,
default uniqueness conflicts, refused/trapped writes, no-op replacements and
unchanged reopen/upgrade. A separately assembled byte/hash oracle covers the
fixture contract.

The subsequent 0.6 managed-time slice declares nonoptional scalar Timestamp
fields with `managed = "created_at"` or `"updated_at"`, at most one of each.
Either role may stand alone. A batch captures its operation time synchronously on first use.
Generated insert inputs omit managed setters. Direct fully authored insertion of
these entities refuses; the typed input returns its prepared assigned times.
Replacement takes a complete entity with its current stored timestamps: changed
or stale timestamp values refuse, creation is preserved, and a real change sets
update time. Single-row session replacement returns the prepared after-image on successful commit.
Equal timestamps are not an optimistic-concurrency token: distinct changes may
share an operation time.
An absent deletion succeeds without changing the revision or cardinality. A surviving
reference still refuses the entire batch. A bounded list of keys may name a target
entity. The engine maintains a reverse entry per distinct target, field and owner.
Lists retain their original order and duplicates in the row. The sum of their
declared reference capacities is bounded to 32 per entity; maintenance validates
both directions before publication. Deletes assign no operation time.
Sessions and multirow callers use the same batch clock. Mounted canister
sessions delegate to the owning store session. This follows frozen IcyDB
`6d421e3`'s session write boundary in `db/session/write/mod.rs`.

This retains IcyDB's frozen-time, no-op and corrupt-order regressions from
`persisted_row/patch/tests.rs`, including rejection of inverted stored time even
when authorable fields do not change. The canonical row codec makes byte equality
the current semantic no-op test. A shared bounded preparation function locates only
the two fixed-width time fields, checks ownership/progression and rewrites update
bytes; ordinary index extraction and commit then enforce final-state constraints.
No generic slot/provenance overlay, mutation interpreter or per-entity executor
is introduced. A no-op validates stored order without rebuilding its index keys.

Managed policy has its own versioned fingerprint trailer; entities without it
retain their existing identities. Row codecs and manifest fields are unchanged.
The added state is transient batch time and static field policy, plus the timestamp
values explicitly authored into an application's rows. Reopen/decode preserve them;
changed policy requires an explicit supported transition. Clock trust remains with
the host, and no cross-canister or strictly increasing timestamp promise is made.

This carries forward frozen IcyDB `6d421e3`'s omission, explicit-value and
insert-only default guarantees, including its narrow-integer regression lessons
from `db/data/persisted_row/patch`. It does not copy that structural mutation
engine, slot/provenance model or SQL default lane: typed construction resolves
omission before the single existing write path. No authoring attribute is removed.

The operation matrix below records retained product scope, not delivered
coverage. `Conditional` means an explicit component/comparator and encoded-size
contract is required; it does not mean dropping the capability for lack of a caller.
Retention does not imply every family or operation is implemented. Count is
available over rows; implemented field counts exclude absent values. The sections
for each type and operation specify delivered support and bounds.

| Type family | Equality | Ordering / index keys | Grouping / DISTINCT | Aggregate inputs beyond count |
| --- | --- | --- | --- | --- |
| Signed/unsigned integers, including 128-bit and U256 | Exact within admitted numeric rules | Exact order; no conversion through float | Same equality as predicates/uniqueness | Sum, average, min/max; explicit accumulator/result range and overflow |
| Decimal | Numeric equality; `1.0 = 1.00` | Comparator and canonical key agree across equivalent scales | Same scale-insensitive equality | Sum, average, min/max; precision/rounding policy must be explicit |
| Finite Float32/Float64 | Declared normalization, including signed zero | Versioned total order over the admitted finite domain | Same normalized equality | Sum, average, min/max; deterministic accumulation/rounding contract |
| Bool, text, bytes | Exact base equality; text transforms are explicit | Declared comparator and bounded key bytes | Same equality and bounded retained key bytes | Min/max where ordered; no implicit numeric conversion |
| ULID, principal, subaccount, account | Canonical identity equality | Explicit identity comparator/key contract | Same identity equality | Min/max where ordered |
| Date, timestamp, duration | Exact typed units | Chronological/numeric unit order | Same typed equality | Min/max, Duration sum and average in milliseconds |
| Enums | Variant name plus payload equality within the admitted type | Canonical name order, then admitted payload comparison | Same variant/payload equality | Min/max when payload ordering is admitted |
| Optional values | Distinguish absence from zero/empty | Explicit absent ordering; contained type rules | One absent group/distinct value; contained type rules | Explicit absent/empty-input semantics for contained aggregate |
| Nested records, tuples, composite keys | Component equality under stable field identities | Conditional lexicographic components and key-size bounds | Conditional canonical whole-value equality | Min/max when whole-value order is admitted |
| Lists | Order-sensitive element equality | Whole-value/element index operations require separate admission | Conditional on bounded canonical element semantics | Whole-value count; arithmetic requires an explicit selected scalar operation |
| Sets/maps | Construction order must not change equality | Whole-value or member access/indexing remains an explicit decision | Conditional canonical set/key/value equality | Whole-value count; no implicit flattening/reduction |

Do not infer arbitrary member queries from storage or grouping support. IcyDB's
inspected contract already refuses map predicates/indexes and restricts nested
paths; retaining these values does not promise previously unavailable traversal.
Any additional restriction of a retained operation still needs a concrete reason.
Accepted 2026-11-14: decimal averages use a documented decimal precision and rounding
mode with explicit overflow errors, rather than a new rational result type or
refusal of every repeating fraction. Accepted 2026-11-15: the result record selects
Decimal scale 0–28, with one final rounding to nearest, ties to even. Overflow
refuses without reducing the selected precision. Continuation must not round
each chunk in a way that changes the completed answer.
As in frozen IcyDB `6d421e3`, the optional entity flag `timestamps` expands
to the two ordinary managed fields before validation. IC DB also accepts
`timestamps(created_at)` and `timestamps(updated_at)` to generate either field
independently. Each form has the same schema identity as its equivalent explicit fields.
Defaults and managed timestamps are authoring/write behavior. The implemented
copy path preserves managed roles and values; changing them is unsupported.
Defaults do not run during copying. Exact comparator identities, supported numeric
results and null/empty outcomes are specified below. The conditional cells still need operation-specific contracts and witnesses.
Removing SQL must not silently remove finite floats,
dates/durations, field-to-field comparison or supported text/collection predicates.

Derived lookup/layout tables remain disposable and need a measured purpose.
Do not serialize caches or hash multiple equivalent schema representations.

The identity sensitivity requirements are settled below. The canonical contract includes
explicit codec, comparator and supplier-format versions where declarations alone
cannot detect a change; it does not require several competing hashes.

| Change | Required admission behavior |
| --- | --- |
| Rust source rename preserving declared logical schema identity; documentation/presentation only | Same contract if encoding and stored semantics are unchanged |
| Logical entity/index identity rename | New contract with an explicit supported transition; no automatic matching |
| Field, nested-type or enum-variant rename | New contract with an explicit supported transition; update references; no automatic name matching |
| Row encoding | Identify accepted source decoder and admitted transition |
| Index key encoding or text order | New contract; reconstruct affected indexes |
| Null order or uniqueness semantics | New contract; validate target ordering/constraints |
| Supplier collection format | Explicit supplier compatibility identity and supported transition |

The native M0 witness exercises these inputs in one bounded canonical byte
contract. Fields are ordered by their exact names, which are included in identity;
enum variant names are included too; entity/index display names and declaration
order are excluded. Those witnesses use the earlier numbered entity/index contract;
the M1 native/Wasm witnesses separately qualify the new named contract. Index column order
and versioned stored semantics are included. This does not detect
an unversioned codec/comparator code change. The selected SHA-256 fingerprint has
a fixed domain and independent golden vector. The type-graph grammar above is
implemented in the product with separate codec/generated-traversal witnesses;
that evidence is not supplied by the small M0 identity probe.
Declaration reordering is compatible only when the actual codec preserves layout.

Direct compatibility names an exact accepted source contract, its proven rule
and the transition installing the target identity atomically. It is not permissive
startup reconciliation. Unchanged identity needs no transition.

### Schema maintenance and the DDL boundary

Use deployment-defined schema and explicit maintenance-window evolution.
Hours-long maintenance is acceptable. Source-plus-target capacity is an accepted
tradeoff; expected scale-out is across canisters, not a demand for in-place
migration to minimize temporary space. Per-message work and cleanup remain bounded,
and insufficient capacity must refuse safely rather than damage retained source.
SQL `CREATE`/`ALTER`/`DROP`, independent runtime catalog editing and online
constraint/index activation are excluded. Internal maintenance still creates
target collections, transforms rows, rebuilds indexes, validates constraints,
publishes the target and cleans retired collections for supported reuse. These operations belong
to one admitted transition, not a general public DDL interface.

A supported executable upgrade must reopen its data. A schema change is separately
classified as unchanged, directly compatible under a proven rule, or requiring
an explicit transformation. For example, adding an optional field is not declared
safe until its row-decoding and index consequences are proved.

The preferred transformation is bounded copy/validation followed by cutover:

1. Install code carrying the target contract, source decoder and versioned Rust
   transformation. This maintenance-specific Rust function computes target records
   synchronously within chunk bounds, without external effects or reentrant
   database mutation; its version and fixed inputs are stable. It is separate from
   ordinary result mapping and does not introduce general query callback hooks.
2. Establish the durable maintenance gate before copying; ordinary reads and
   writes close and source data stays frozen.
3. Copy the whole database into a fresh target allocation and build its indexes in bounded
   chunks. Commit each chunk's rows, indexes, allocator changes and progress in
   one message; a trap must revert the whole chunk, including progress.
4. Complete validation over all affected dependencies before publication.
5. Atomically switch the manifest/root to the target and reopen admitted access.
6. Clean recorded retired source collections in resumable bounded steps once
   recovery obligations permit it. Reuse requires explicit ownership and format
   admission; cleanup does not return their backing to a global free pool.

For example, adding an index changes the declaration, deploys an admitted
transition, builds and validates the index during maintenance, then publishes
the target. The initial product deliberately copies unchanged entities too;
selective copying or compatible collection reuse needs measured justification
and a separate ownership/publication contract. Retain source until
cutover is committed and recovery obligations are settled. Prove peak space and
bounded cleanup; reject this candidate if it exceeds the declared capacity envelope.
In-place rewriting is not an automatic fallback.

Specify the allocation, traversal and recovery guarantees IC DB needs. Qualify these against each selected supplier release before using its measurements to guide optimization.

#### Stable storage supplier

IC DB uses IC Storage named allocations and its V1 directory and B-tree. The [product lockfile](../../Cargo.lock) records the resolved supplier version. Stores created with 0.80.0 through 0.80.5 reopen directly. Existing 0.78 and 0.79 backing requires export with the previous release and import into fresh storage. IC DB owns the row, index and job codecs.

IC Storage's existing allocation reset is an investigated candidate for alternating reusable
collection slots: a later target may use a fully retired slot after source
preservation obligations end. Reset must be authorized by the durable role and
committed atomically with the slot's new format/progress identity. Never choose a
slot by emptiness alone or reset the live source. Fixed-slot reuse keeps allocation
mechanics in the supplier, but introduces database ownership/role checks and
retains each slot's high-water capacity. The capacity probe below tests the reset
and copy mechanism only; complete alternating cutovers, cancellation, index-slot
ownership and obsolete-executable refusal would be required before selecting it.
Do not advance this into the product architecture merely to accommodate the
current supplier; retain the probe as evidence pending the planned overhaul.

The durable maintenance record retains source and target contract identities,
source/target collection identities, immutable transformation identity/version
and fixed inputs, progress and current phase. This is operation-specific recovery
state, not an ordinary-write WAL or arbitrary transaction replay service.
Resume requires explicit support for that exact transformation, even when source
and target schemas match. Changed transformation code requires a deliberate
restart from preserved source or a separately proven recovery transition; hashing
the whole executable is unnecessary. Retrying cannot select a new source silently;
cancellation before cutover cannot expose target data. After
cutover, cleanup resumes against the retired source, not the live target. Derive
phases from actual irreversible boundaries, not accounting-only transitions.

All supported executables interpret one durable maintenance gate:

| Durable state | Admission and recovery |
| --- | --- |
| Source live, no transformation | Source-compatible executable may serve |
| Source frozen, target building/validating | Ordinary access closed, including under source executable A |
| Cancelled before cutover | Bounded target cleanup; reopen source only under a source-compatible executable after the gate safely clears |
| Target published | Target-compatible executable may serve; source-only executable refuses |
| Retired source awaiting cleanup | Cleanup touches only recorded retired allocations |

A maintenance-only source decoder in B does not authorize B's typed API to serve
the source after cancellation. Source retention after cutover does not promise
rollback after target writes. Before publication, validate the full affected
dependency set of rows, indexes and selected constraints, including unique-value
collisions introduced in different chunks.

Failed validation never publishes the target. Supported code may resume or cancel
the recorded transformation while preserving source. Canic exposes authorized
maintenance controls; it does not own progress or implement another recovery path.

**First M3 product increment (0.16).** `SchemaTransition` identifies the source
and target fingerprints, a nonempty semantic name of at most 64 UTF-8 bytes,
nonzero u32 transformation version and at most 256 fixed input bytes. The
constructor admits two different compiled contracts; this does not provide a
decoder for an otherwise unsupported historical codec. Name and inputs retain
their exact bytes. Transformation behavior/version discipline remains explicit.

`Database::begin_maintenance` consumes the live database and replaces its sole
manifest with a bounded `ICMT0001` record after preparation. The source-frozen
record is at most 421 bytes: magic, source/target fingerprints, original incarnation,
phase zero, transformation version, name and inputs. Variable fields reuse the
owned codec's fixed-u32 framing and strict bounded decoding. These formats were
introduced as version 01 in 0.16; 0.19 versions both frozen and live metadata.
The longer frozen record is refused even by 0.15's ordinary
manifest reader; adding a separate marker that old code would ignore is insufficient.
Current ordinary open validates the gate and returns `Maintenance`. No normal
read/write API is exposed on the maintenance handle, which retains the supplier's
exclusive non-cloneable lease. Opening a second live handle cannot bypass it.

`Maintenance::resume` shares gate decoding and requires every identity component
to match the supported executable declaration. Wrong identities, malformed bytes
and unknown future phases refuse without repair. Dropping the handle keeps the
source frozen. This increment admits only the phase before target allocation or
copying, so `cancel` can restore the original live manifest in one synchronous
replacement. Source-compatible code can then reopen; target-only code still
refuses. Both freeze and cancellation roll back if the enclosing IC message traps.
Rows, indexes, revisions and incarnation are preserved; physical allocation is
not promised to shrink. Resuming and refusing do not mutate backing.

`Maintenance::source_page::<E>` accepts the exact compiled source schema and an
admitted source entity decoder. It reuses primary query traversal with 1–32
candidates and 1 byte–128 KiB encoded output per call, including whole-row validation,
primary-key consistency and retrying an unreturned byte-limited row. An individually
oversized row refuses; only absent continuation establishes completion. It does
not expose ordinary fluent queries or target writes through the frozen handle.
The existing bounded cursor framing binds a maintenance-specific domain, the
complete transition, incarnation, entity and its atomic source revision. Thus
cancel/edit/refreeze cannot silently continue an old scan, even if edits restore
old values; a no-op leaves the sequence unchanged. Reading adds no durable state.
These caller-controlled positions establish neither complete migration coverage
nor durable copy progress. Target writes and their progress must eventually commit
together under a separate proven ownership/publication protocol.

The bounded traversal retains the indivisible-row refusal lesson from frozen
IcyDB's `schema/migration_execution/tests.rs`; it reuses IC DB's scanner rather
than copying IcyDB's migration executor or journal. Native and Wasm witnesses
cover byte retries, source decoder admission, cursor invalidation and paging
across executable upgrades while ordinary access remains closed.

**Whole-database copy (0.17).** `Maintenance::begin_copy` accepts fresh host-provided
governed memory and a fresh nonzero target incarnation. Each source entity keeps
its name and primary-key declaration in the target, producing exactly one
target row per source row with unchanged keys. This extends 0.16's one-entity
mechanism without a planner or a second executor. Whole-database copying is the
selected initial product contract; selective reuse is deferred, not prebuilt.

The caller selects the next typed operation using `next_entity()`, in canonical
schema-name order. `copy_next::<Source, Target>` applies the explicitly versioned
Rust transformation; `copy_unchanged::<E>` uses the same path and requires the
entity's complete declaration to be admitted by both schemas. A changed declaration
cannot use the unchanged shortcut. Empty source entities must also be visited. Progress
records one entity ordinal plus its bounded cursor, not a persisted program or
dependency graph. Every source entity is copied and every target index rebuilt.
After resume, `SchemaCopy::status()` reads the admitted checkpoint already in
memory. The host sees one validation stage across both passes, can distinguish
readiness for publication from cancellation, and decides when to publish.
Frozen IcyDB `6d421e3` likewise reads phase from its migration record
(`db/schema/migration_record/mod.rs`). Here the host needs no second progress record.
`CopyStep.complete` means all entities are copied; a completed entity alone does
not authorize validation or publication. Wrong entity order/pairing refuses intact.

Private copy inserts defer reference existence checks until complete validation.
Ordinary inserts/replacements/deletes still enforce final-batch references. Shared
reference extraction and target decoding keep absence, zero keys and key-type
semantics identical. Final validation checks references within each complete
collection, allowing cycles and referencing rows copied before their targets.
Missing targets prevent publication and leave cancellation available. A compiled
target may add empty entities. Target initialization creates their ordinary
zero-count, zero-revision metadata. They have no source copy step. Target
validation checks that metadata, rejects rows without source peers and verifies
index owners. A copied row with a present reference into an added, empty entity
fails target validation. After publication, a newly inserted row may reference
a migrated owner and protects it from deletion under the ordinary batch rules.
Removing entities, deleting source rows, changing keys and split/merge transforms
remain explicitly unsupported; these need deliberate future contracts.

**Managed timestamp preservation (0.17).** Source and target must retain the same
managed roles. The explicit transformation may rename their fields but must preserve
each role's value. Adding/removing roles and changing timestamps refuse; deliberate
time-policy transformations remain later work. The private copy-insert mutation
carries expected source times into shared batch preparation, which checks them
before persistent mutation. Ordinary inserts and replacements retain their existing
time policies. No host clock runs during copying. Final validation also compares
managed values across the two allocations. Codecs enforce creation/update ordering;
rebuilt timestamp indexes use the normal index codec. No persisted format, phase,
authoring attribute or public import bypass is added.

Frozen IcyDB's `migration_planner/tests.rs` at `6d421e3` exercises managed/generated/
indexed entities through field renames and checked casts. We retain that coverage
obligation using an explicit typed transform and shared commit preparation, without
its runtime planner or accepted-source lineage catalog. Native and Wasm witnesses
preserve distinct creation/update times through renaming, index reconstruction,
interruption and cutover, then check ordinary update policy on the published target.

`SchemaCopy` retains both exclusive leases. Its bounded `ICCP0001` envelopes carry
the existing exact transition/source identity frame, target incarnation and role.
The source role is immutable during copying; the target records copying plus a
bounded entity position/cursor, copied, validation progress, ready, cancelling or cancelled;
cutover records the retired source role. These operation records are at
most 1005 bytes and reuse existing strict identity/cursor codecs. Position zero uses the original copying tag.
Positions 1–127 use tag 9 and the existing one-byte ordinal. Resume also checks the ordinal against the
exact compiled schema. Original one-entity checkpoints remain supported. Ordinary open
validates the envelope and refuses all these roles. Pre-copy `Maintenance::resume`
cannot reopen them and therefore cannot bypass target cleanup. Resume compares
both identities/roles and the supported executable before exposing operations. The admitted copy handle carries only target progress. A retired-source handle admits its own allocation role before cleanup.

`copy_next` reads only its durable continuation, prepares a bounded source page,
invokes the versioned synchronous Rust function with fixed inputs, checks unchanged
keys, and builds ordinary target inserts. The ordinary commit path validates rows,
builds indexes and detects uniqueness conflicts even with earlier chunks. The
next checkpoint is encoded before mutation and installed after the batch within
the same message, with no recoverable refusal after mutation begins. A refused
chunk leaves progress and target entries unchanged; an IC trap rolls back both.
Exhausting an entity advances to the next; exhausting the whole source records
copied, without authorizing publication.

`cancel_step` removes at most 32 target entries per call. Once cleanup starts,
copying refuses. Only after all entries except the ownership manifest are removed
does the same message mark the target cancelled and restore the source live
manifest. Interrupted cleanup resumes against the identified target; unknown
phases and changed executable identities refuse intact. The target retains a
closed tombstone and physical allocation. No resetting or allocation reuse is
implemented. Fresh allocation admission uses the supplier's existing
empty-memory proof, not heuristics about empty logical collections.

`validate_next` requires completed copying, then scans all physical source entries
followed by all target entries, at most 32 per call. A successful chunk checkpoints
its bounded physical key; failed chunks leave progress unchanged. Both collections
remain frozen across calls/upgrades, and copying refuses once validation starts.
The shared validation function checks each admitted revision, complete row framing
and primary-key agreement, corresponding row existence in the other collection,
every expected index's owner, and every stored index's membership in its owner's
decoded row. It rejects unknown namespaces/entities, missing rows/indexes, orphan
or stale indexes and conflicting unique ownership. The two passes establish exact
key coverage; neither source-only nor target-only traversal suffices. Existing
row/index codecs and ownership checks remain authoritative. Each validated row
has at most eight index and sixteen reference checks under the admitted schema.
At each pass's start, all declared revisions (at most 128) are checked, including
those of empty entities. A positive count at revision zero is corrupt even when
both counts agree. A positive revision with zero rows is valid after deletion.
No transform is rerun
or arbitrary callback executed during validation.

Only after both passes reach exhaustion does the target record ready.
`publish` consumes the handle, prepares both manifests, then marks source retired
and replaces the target gate with its ordinary live manifest in the same message.
It returns the target database. The host owns allocation selection for future
opens and must select the target after publication; this API does not add an
allocation-routing catalog. Any durable host routing change must share the same
synchronous message if it is to be atomic with publication. Source bytes stay
preserved but every ordinary open, maintenance resume and cancellation path
refuses retired source admission. Target writes do not revive a rollback path.
The successive-copy PocketIC fixture stores the host’s active allocation in a
separate stable cell. A trap after updating the cell reverts both manifest changes
and the selection. After upgrade, the same host read observes frozen B after the
trap, live B after cancellation, or transformed C after successful publication.
Retired-source cleanup follows the separate explicit host retention decision below.

**Retired-source cleanup (0.17).** `RetiredSource::resume` requires the exact
transition, source incarnation, target incarnation and retired source role before
exposing deletion. Live, copying, cancelled or mismatched allocations refuse intact.
The handle owns only source's exclusive lease; it cannot open or mutate target.
`cleanup_step` removes at most 32 entries using the same bounded key-selection
helper as cancellation, without decoding historical values. Every removal shares
the current IC message's rollback boundary. Removed entries are progress, so
interruptions need neither a stored cursor nor another phase. The unchanged retired
manifest remains after completion, keeping source closed and identifying ownership.
Repeated completion performs no mutation. Cleanup cannot reset or reuse the
allocation and makes no physical-shrink promise.

This retains IcyDB's requirement to resolve cleanup ownership before mutation
(`migration_execution::cleanup_migration_staging_page` at `6d421e3`). Its physical
generation/domain discovery is unnecessary for this narrower contract: the whole
identified source allocation is retired. Partial/shared-allocation retirement is
not implied. Native and Wasm probes cover identity refusal, bounded progress,
trap rollback, upgrades, idempotence and preservation of target data. A recorded
0.16 executable additionally checks admission with partially cleaned source.

This retains IcyDB's private-candidate and atomic row/index/progress obligations
from `schema/migration_execution`, replacing its page journal with the proven
synchronous IC rollback boundary. It introduces two bound operation manifests,
not a second row/index representation, migration planner or ordinary-write WAL.
Native witnesses independently inspect rebuilt row/index bytes and cover
cross-chunk collisions, mismatched custody and cleanup progress. Wasm probes trap
after target initialization, copying, validation checkpoints, publication and
cleanup, compare complete backing bytes, and resume across upgrades. Copied data
is served only after validation and publication. Whole-database native/Wasm
witnesses cover unchanged and empty entities, interrupted entity progress,
complete-target reference refusal/cancellation, index reconstruction and atomic
publication. Native cases additionally cover cycles and missing empty-entity revisions.
This retains IcyDB's bounded final-validation obligation (`final_validate_migration_page`
at `6d421e3`) without its planned-program traversal or maintenance budget framework.

This retains frozen IcyDB `6d421e3`'s exact migration-identity and closed-phase
invariants from `schema/migration_record` and its tests, plus its refusal of
unsupported migration recovery in `startup/tests/migration_failures.rs`. It does
not copy the runtime schema planner, accepted-head reconciliation or commit-marker
journal. Freeze/copy use bounded operation-specific manifests and exclusive
maintenance handles, without a new crate or generic job executor.

Native probes compare every source row/index/revision entry and independently
frame the gate. Wasm probes freeze, reopen, reject a different executable's
transition version, and roll back freeze/cancel traps against raw stable backing.
The current fixture refuses ordinary reads and writes while frozen and reopens
after cancellation and upgrade. `make m3-maintenance` exercises this sequence.

**Successive migration witness (0.17).** The same Wasm host now runs A → B,
ordinary B replacements/inserts, then B → C using a third fresh allocation. C adds
a field and index. The 0.23.21 fixture also adds an empty entity in C. B → C resumes across
upgrades; changed transformation versions and stale A → B operations refuse intact.
Cancelling the second migration restores B with its intervening writes, never A.
After publication, the new index returns transformed old and newly inserted rows,
and ordinary restricted deletion remains active. A's independently bound cleanup
can run while B is frozen; B cleanup after C publication preserves C. Traps compare
complete backing at initialization, copying, publication and cleanup boundaries.
Physical backing is recorded separately from logical cleanup.

This retains the exact-identity/fresh-progress obligation in frozen IcyDB's
`terminal_handoff_record_rejects_active_reset_wrong_database_and_carried_progress`
(`schema/migration_record/tests.rs`, `6d421e3`). IC DB needs no terminal-handoff
record or commit-marker journal: the existing manifests bind each pair and fresh
target checkpoints. The witness adds no product state or execution mechanism.
The separate capacity witness below qualifies a larger selected shape. Allocation
reuse and broader production resource envelopes remain outstanding M3 obligations;
these witnesses do not establish capacity for arbitrary repeated upgrades.

**Migration capacity witness (0.17).** A qualification-only `maintenance-faults`
variant copies 128 source rows into the existing eight-index envelope schema.
Rows are 4096 bytes and physical index keys 512 bytes. Copy calls admit at most
32 rows and 128 KiB of encoded source rows. The caller can change either limit between
steps. When the remaining bytes cannot hold the next row, the checkpoint must
preserve that row for the next call. If the first pending row exceeds the entire
byte allowance, the step returns `RowTooLarge` with the existing checkpoint intact. The existing backing-fault wrapper rejects
real supplier `grow` requests during copying. Whole-backing comparison covers
rows, indexes, allocator metadata and checkpoints; the same chunk must complete
after upgrade with growth allowed. Both runtime allocation and database errors
remain observable normal refusals where returned, rather than forced host traps.

The capacity fixture then freezes the indexed target and copies it to a fresh
third allocation, adding an empty entity. The independent write-envelope byte
oracle checks every row and index after each retired source is cleaned. The
[allocation measurements](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#byte-limited-migration-recovery-0276-worktree)
record physical storage across both migrations. Validation and cleanup must finish within explicit call bounds, with IC
instruction counts recorded for each phase. This preserves frozen IcyDB's
indivisible-row/index-work obligation from
`migration_page_limits_qualify_every_indivisible_rewrite_resource` (`6d421e3`),
without its journal-specific resource accounting or a new product budget tracker.
Qualification owns the additional executable and fault controls. Larger tree
shapes, reference-heavy workloads, heap peaks and supplier changes still require
separate evidence; no allocator optimization or reuse guarantee is inferred.
The selected Storage 0.74.1 run completed at maxima of 118,030,506 copy,
61,016,055 validation and 3,366,626 cleanup instructions per chunk. These include
host admission and supplier work under the qualification fault wrapper, excluding
transport. Qualification records the exact workload and bounds; these are measured
samples, not universal budgets or comparable IcyDB performance claims.

**Local migration demonstration (0.18).** `db migration-demo` exercises a fixed
compiled `Item` transformation in a separate disposable allocation pair. It widens
an integer field, adds an indexed label, copies two rows per call and performs a
real local executable upgrade before continuing. Existing product manifests own
resume, validation, publication and retired-source cleanup; the CLI retains no
migration checkpoint or second state machine. Final output reads the rebuilt
index. The ordinary console database remains usable, including after the upgrade.

This carries forward IcyDB's explicit-progress and validation-before-publication
lesson from `db/schema/application` (`6d421e3`), not its proposal/status catalog,
schema planner or generated migration controls. The fixed fixture protocol lives
only under `retained-console`, without fault injection or product endpoints.
Canic still owns production authorization and endpoint composition. `make m3-cli`
checks the installed command and independent wrong-phase/upgrade behavior; this
is an executable example of the selected contract, not another migration engine.

A Boolean filtered index stores the field and required value in its schema fingerprint. Typed writes check the flag on the new row. Stored-row inspection uses the same flag when deriving old entries and validating owners. Schema copy rebuilds entries under the target declaration. Scalar reference deletion checks require a complete reverse path. Frozen IcyDB also binds filtered-index membership to schema field identity. IC DB admits one equality on a required top-level Bool and uses the existing sparse-entry representation. [Frozen schema predicate contract](https://github.com/dragginzgame/icydb-legacy/blob/6d421e3601a3d71e42af23ea5fe6b168cb6ef2ac/crates/icydb-core/src/db/schema/index_predicate/mod.rs)

## 5. Reads and query semantics

IC DB owns detailed inspection of its compiled schema. The local console uses the same
entity and named-type selection. Canic and the embedding application own remote
transport, authorization and endpoint qualification.
Native row browsing uses the store roster to resolve a stable key and the query planner to read a primary-key page. The host supplies an entity and top-level field allowlist on every call. A visible structured field includes all its members. Primary-key components must be visible because a continuation contains its traversal position. The cursor also binds the projection, executable schema and database incarnation. The page exposes typed values using the admitted schema and borrows variable-length scalars from its projected bytes. Each projected row reserves four bytes for omitted-field positions. Key components have priority when allocating the remaining budget. An oversized value gets a typed truncation marker. Exact relation lookup admits each primary-key component against the target schema and reads the inclusive point bound using the same executor. The [frozen shell call boundary](https://github.com/dragginzgame/icydb-legacy/blob/6d421e3601a3d71e42af23ea5fe6b168cb6ef2ac/crates/icydb-cli/src/shell/call.rs) placed remote invocation outside rendering. IC DB keeps transport with the host and uses its existing fluent executor for these reads.

A successful row page with no continuation has exhausted its matching results. An in-memory
sort can supply one complete page. When a further distinct output position exceeds the
page cap, it refuses with `TooManyRows`. Explicit `top(n)` retains ranked winners
and reports their execution cost. Its result carries no continuation. Both operations
use the same planner, comparator, DISTINCT identity and work bounds. The frozen
[scalar paging regression](https://github.com/dragginzgame/icydb-legacy/blob/6d421e3601a3d71e42af23ea5fe6b168cb6ef2ac/crates/icydb-core/src/db/session/tests/cardinality_tiebreak/scalar_page_limits.rs)
checks that resource bounds preserve continuation semantics. IC DB keeps bounded
in-memory ranking available through a separate terminal.

Named record projection uses `select_as::<R>()` before choosing a terminal.
Retained aggregate operations and grouped result paging live on `query.retained()`.
Store identity, revision checks, job checkpoints and cursor encoding follow their existing contracts.


Key pages and count pages can consume index membership directly. Applicable predicates must be proven by the admitted traversal. A residual predicate requires owner validation. The explicit key terminal admits the same physical membership trust as covered counts, while ordinary projected reads continue checking each owner. Page counts own no retained state and bind a continuation to the query and terminal. Separate messages observe live data. This differs from the frozen predecessor’s metadata-only exact count, which required a complete cardinality proof. [Frozen exact count](https://github.com/dragginzgame/icydb-legacy/blob/6d421e3601a3d71e42af23ea5fe6b168cb6ef2ac/crates/icydb-core/src/db/session/query/exact_count.rs)

Synchronous scalar extrema may stop at a proven ordered endpoint. A covered range, a required fixed-width operand and a matching physical order establish that the first validated row contains the winning value. Grouped and retained extrema keep their full reduction semantics.

A complete bounded read returns `TooManyRows` when it observes a result beyond
the caller's row cap, after DISTINCT when applicable. Work and byte exhaustion
can leave cardinality unknown and return a resource error. The caller can restart
a pageable read with its ordinary cursor API. This preserves the distinction
between the result cap and page budgets exercised by the [frozen scalar page
tests](https://github.com/dragginzgame/icydb-legacy/blob/6d421e3601a3d71e42af23ea5fe6b168cb6ef2ac/crates/icydb-core/src/db/session/tests/cardinality_tiebreak/scalar_page_limits.rs).

The optional `explain` feature describes the admitted fetch plan from schema and request data. It uses the same physical bounds, clause coverage and ordering decisions as the engine. A bounded sort can therefore be explained before the caller knows whether the actual candidates will fit its work limit. The page owns the execution counters. Frozen IcyDB also kept explanation outside execution. IC DB exposes typed page diagnostics for its fluent interface. [Frozen explanation module](https://github.com/dragginzgame/icydb-legacy/blob/6d421e3601a3d71e42af23ea5fe6b168cb6ef2ac/crates/icydb-core/src/db/query/explain/mod.rs)

Storage checks each encoded map key against the 512-byte bound before binary search. Every in-bound byte string admits a `StoreKey`, whose derived order compares its bytes lexicographically. The borrowed comparator therefore needs no allocation or field decoding. Row and index readers still validate the selected entry. Frozen IcyDB `6d421e3` compares decoded index components in `db/index/key/codec/mod.rs`; IC DB already encodes their ordering in the physical key. [Installed bulk-read measurements](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#borrowed-key-comparison-on-storage-0806)

When two fixed operands have the same integer type, the planner compares their typed values directly. This preserves the order of their physical components across signed boundaries and all supported widths. Other ordered scalar operands retain their component comparison.

Ordinary query cursors may expire across deployments. Within a deployment, a cursor resumes an admitted traversal after its query binding and physical position pass validation. The planner selects the access path. The cursor module binds that choice and the admitted query terms. Frozen IcyDB `6d421e3` also distinguishes continuation identity from the window and current position in `db/cursor/signature.rs`. IC DB includes its physical prefix in the binding because it resumes from a stored key.

For an explicit compound index, plan admission extends the supplied prefix through consecutive components fixed by filters, up to the physical key limit. Range traversal and key-only count coverage use that same prefix to locate the next comparison field. Cursor binding uses the originally admitted prefix and query terms. Frozen IcyDB `6d421e3` also describes an equality prefix followed by one bounded component in `db/access/path/mod.rs`. IC DB uses its encoded prefix directly.

A full primary-key page checks whether the next key belongs to the entity. Storage 0.80.3 advances the positioned iterator without loading an external value. The last returned row remains the continuation. Frozen IcyDB `6d421e3`, `db/executor/pipeline/contracts/execution/inputs.rs`, also discards lookahead after deciding continuation. The primary page needs only the namespace because it has no residual predicate. [Installed page measurements](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#primary-page-lookahead-on-storage-0803)

Storage 0.80.0 range entries own their buffered key and value. The shared scanner consumes that entry, then applies IC DB's physical-key, row and index validation to the transferred bytes. Continuation uses the same ordered key as before. Frozen IcyDB `6d421e3`, `db/session/tests/cardinality_tiebreak/seek_intersection.rs`, checks ordered continuation against the remaining results after each token. The installed listing probes qualify that invariant here. [Matched instruction and allocation measurements](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#query-reads-and-b-tree-sizing-on-storage-0800)

Single-result terminals finish query admission before deciding whether they need a cursor binding. A cursorless `first()` or `try_one()` returns an optional row and skips the binding hash. A resumed `first()` checks the incoming binding and physical position. Paged reads and retained jobs continue to bind their query shape. [Single-result measurements](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#cursorless-single-result-queries-on-storage-0800)

Synchronous count, existence and threshold plans reject incoming cursors and return a scalar. They skip the cursor binding hash after query admission. The plain entity count still reads its maintained metadata directly. A count proven by a bounded key range uses Storage’s key-only iterator, which skips external row payloads. If the final bounds are the same inclusive key, a covered count checks physical presence once. The validated path reads each required row. Frozen IcyDB `6d421e3` also requires an authoritative presence check for a requested primary key in `db/query/plan/covering/mod.rs`. [Exact-key count measurements](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#exact-key-counts-on-storage-0802) [Installed range-count comparison](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#key-only-range-counts-on-storage-0801) A retained count binds the request so an advance can verify the original query. [Count and existence measurements](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#synchronous-count-and-existence-planning-on-storage-0800)

In application collections, `Id<E>` delegates hashing and ordering to the primary key, as in IcyDB `5538760`, `types/identity/id.rs`. These operations require traits on the key alone.
Fluent predicates accept an owned or borrowed `Id<E>` wherever they accept
its raw key. This follows frozen IcyDB’s `value/input` conversion at `6d421e3`.
Direct lookups check the entity brand at compile time. A field predicate
checks the underlying scalar type during admission, including on references.

A scalar literal predicate may select one child of a named record. The static
`field_path!` spelling joins generated field names. Admission resolves the pair
before physical path selection and binds the child position and exact literal to the query.
The residual evaluator reads the typed literal or resolved field from the admitted term.
Filtering and sorting share the same field position and optional-member reader.
This follows frozen IcyDB `6d421e3`'s separation of schema-aware predicate
validation from traversal in `db/query/predicate/validate.rs`. The executor reads
the child from the validated parent span using the row codec. Absence at either
level gives the ordinary absent scalar. The planner uses that same rule when
a filter fixes the parent to absence. A present parent still permits absent optional children. Presence filters use that scalar's
presence directly and skip encoding a comparison key.
For same-row relational comparisons, either operand of `filter_fields` may be
a direct scalar record member. Both paths are resolved at admission and bound
to continuation identity. The shared scalar comparator treats two absent
operands as equal and requires presence on both sides for ordered comparisons.
This extends frozen IcyDB `6d421e3`'s resolved field-slot comparison
(`db/predicate/resolved.rs`) to the existing bounded record-member reader.
Text and Blob members also accept literal `StartsWith` through the same typed
comparison and encoded prefix bounds as top-level fields. An empty prefix matches
every present value, including an empty member. An absent parent or member fails
the prefix predicate. An indexed member can answer the bounded count from keys.
With `filter_fields`, the prefix can come from another field or direct member
of the same row. Both operands must be present and must both be Text or both
be Blob under the existing field type checks. A varying prefix requires a row
comparison and consumes the scan's candidate budget.
Direct Text and Blob members also support `EndsWith` against literals and fields.
Like the suffix predicate in frozen IcyDB `6d421e3` (`db/predicate/semantics/mod.rs`),
this compares the end of the value. Normal index order supplies no suffix seek.
The member suffix predicate reads candidate rows within the existing work budget.
Two mandatory literal prefixes on the same field must agree over their shared
leading bytes. Suffixes follow the same rule over their trailing bytes. This
extends the compatible repeated-prefix case in frozen IcyDB `6d421e3`
(`db/query/plan/planner/range/tests.rs`) to unindexed scans and suffixes.
Unindexed member predicates use the ordinary residual row work budget. Ordering resolves the same path and reads the
validated scalar for the bounded complete sorter. A missing parent and missing
member share one absent sort key. Ordinary direction and primary tie-breaker
rules apply. A physical member index admits one indexable scalar in a
required or optional record, with nonunique membership. If either the parent or the member is optional, the index uses one optional key tag. A missing parent and a missing member produce the same absent component, followed by the owner ID. Assigning, changing or clearing the parent maintains the entry in the row batch. Typed writes copy scalar operands or borrow Text and Blob at the generated
field access. Subaccount retains its by-value operand identity. Text and Blob
reuse the flat index codec's zero escaping, terminator and complete-key cap.
Frozen IcyDB `6d421e3` uses the same byte ordering in
`db/index/key/ordered/segments.rs`. Member admission shares the flat index scalar check. A primitive-backed
newtype uses the inner key encoding. A unit enum carries its compiled definition
when admitting operands and uses canonical variant ordinals in keys. This retains
the enum identity check exercised in frozen IcyDB's
`db/index/key/build/accepted_enum_tests.rs` using IC DB's existing schema graph. Literal equality and range bounds use the existing ordered key encoding. Range
admission matches both parent and member. Each bound applies to every owner
tied on its scalar value. A default-order row query still preserves primary-key
order. A count fully covered by the range can count index entries directly.
A typed write reads the member directly. Owner verification, replacement and
deletion derive the same component from the validated parent span. Frozen IcyDB `6d421e3` uses the same field-path key
builder for maintenance and integrity verification
(`db/index/plan/mod.rs` and `db/index/plan/integrity.rs`). Preserve that
agreement between typed writes, stored-row decoding and owner verification.
The [matched index control](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#direct-record-member-growth-and-read-cost-0265-development)
and physical-key probe cover a required Nat16 member on insert, lookup,
replacement and deletion. The experiment supported reusing the existing key
codec and owner verification. A product index must bind both parent and member
in its schema contract. Changing the member under the same logical index name
requires an admitted transition and rebuilding the index. The fingerprint frames parent and member separately under a tag outside the
flat-field length domain. Existing flat indexes retain their grammar.

An ordinary indexed read validates the complete owner row and its membership
in the visited index before residual filtering. Frozen IcyDB’s integrity
verifier derives the expected physical key for one index from the owner;
mutation preparation separately checks old membership across affected indexes.
Its regression cases distinguish a missing owner from a decodable owner with
a divergent key. [Verifier](https://github.com/dragginzgame/icydb-legacy/blob/6d421e3/crates/icydb-core/src/db/integrity/derived/mod.rs#L441)
· [Regression cases](https://github.com/dragginzgame/icydb-legacy/blob/6d421e3/crates/icydb-core/src/db/session/tests/derived_integrity.rs#L274).

IC DB compares the visited entry’s namespace, encoded components and owner suffix
directly. Stored-row inspection validates the fields before the canonical key
encoder derives their components. The owner check compares those bytes with the
visited entry. For a list-reference reverse entry, the verified owner suffix delimits the target key. Validation decodes it with the declared list item type and checks membership in the owner’s decoded links. Repeated references share one physical entry. Entity-supplied index bytes undergo a separate framing check.
A scan reuses its index buffers for successive owners within one page.
Reads still derive the component bytes of other indexes on the row and enforce the 512-byte
complete-key limit, including the suffix on non-unique indexes. Only writes
and maintenance operations that need physical keys assemble the full keys.
An ordinary query checks membership for the visited entry; verifying the
existence of every expected entry belongs to complete collection validation.
The [three/eight-index listing measurement](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#ordered-document-prefix-listing-0234-worktree)
records both the cost of additional indexes and the effect of this change.

Bounded Blob fields support exact equality/range comparisons, indexes, ordering,
DISTINCT, grouping, and synchronous/retained min/max. Operands are borrowed
`IndexValue::Blob(&[u8])` (or slices through `Into`), never coerced from Text.
Unsigned raw bytes compare lexicographically; a shorter proper prefix sorts first.
Absence, empty bytes and a zero byte are distinct. `StartsWith` also accepts an
exact Blob operand; an empty prefix matches every present value. A selected index
can seek the prefix on its first unfixed component. `EndsWith` accepts exact Blob
suffixes as a residual predicate; empty suffixes match present values only.
The fixture CLI exposes this through `--payload-suffix HEX` on `db query
BinaryObject` and `db aggregate BinaryObject`, combined with prefix/range bounds.
It uses the same engine predicate and retained-job identity; the private fixture
request shape changes with its paired CLI, without a durable-format change.
Blob substring matching, sums/averages and primary keys are not admitted.
Native composition checks cover optional Blob DISTINCT and retained grouped
min/max whose late winners change prefix membership. Group filtering, aggregate
ordering and limits apply only to completed winners, with reopen between work
chunks and result pages; see the [qualification receipt](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#blob-prefix-composition-022).
This retains the post-aggregate selection invariant represented in frozen IcyDB
`6d421e3`'s `executor/aggregate/runtime/tests.rs`, without copying its general
compiled-expression evaluator. Existing comparison and finalization paths suffice.
Shared key encoding escapes zeroes and terminates each component, retaining the
512-byte complete index-key bound, comparison/state bounds and output refusal
rules. Stored Blob encoding is unchanged. An authored Blob index changes schema
identity and requires the same explicit transition as any other added index.

`Database::cardinality::<E>()` reads the maintained whole-entity count without
enumeration. It admits the entity and requires well-formed metadata; it does not
validate stored rows/indexes or detect an arbitrary well-formed counter corruption.
`cardinality_by_name()` exposes the same metadata for inspection of an exact
name in the admitted schema. The CLI uses it for every listed entity; unknown
names refuse. Typed calls retain full type-contract admission. This adds no
dynamic query frontend, per-entity dispatch registry or persisted representation.
Fluent `count()` admits the request before reading maintained cardinality for an
unfiltered entity, counting index entries when the selected index range proves the
full filter, or counting physical row keys when the primary-key interval proves
the full filter. A fixed key can satisfy an entire OR clause. Any remaining
row predicate requires reading the owner. As in frozen IcyDB's exact count
admission (`6d421e3`, `db/session/query/exact_count.rs`), a shortcut requires
proof for the full predicate. Primary intervals use the existing bounded
traversal and require no maintained range counters. The [primary-range count measurements](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#primary-key-range-count-costs-0235) separate database opening and execution. Index scans retain the work budget. Metadata and index-only counts
trust the corresponding stored state. Explicit `count_validated()` checks the
visited rows and their selected index entries. Prefix metadata counts remain unimplemented. A work limit is never
silently reinterpreted as a partial exact result.

Fluent Rust builders construct one admitted operation representation. There is
no SQL parser, SQL adapter or separate public dynamic query API. Runtime values
and conditional builder composition can still support application-selected
filters and ordering; applications map their allowed inputs into fluent calls.
Do not replace SQL with a general string-based expression language.

The intended fluent surface is broad within one entity: composable predicates,
field projection, indexed lookup/ranges, ordering, pagination, multi-field grouping,
distinct results, count, sum, min, max and average, with group filtering and ordering
by aggregate results. These are accepted baseline capabilities. M0 specifies exact
types, null/empty/overflow behavior and distinct field/tuple equality. Review
computed expressions and richer ordering on their fluent usefulness and bounded
implementation, not whether SQL originally motivated them. Joins and window
functions remain excluded; broader relational machinery is not implied.

Specify composition before builder spelling. M0 uses a few worked queries with
small inputs, exact outputs, limit/continuation placement and explicit refusals.
Resolve input versus group limits, the distinct projection/tuple, counting distinct
values, post-group filters, ordering stages and equivalent/rejected method orders.
A scan work budget yields incomplete execution; it never silently limits the
mathematical input and turns a whole-query aggregate into a prefix aggregate.

The original native composition witnesses use this input:
`(id, category, value)` is `(1,A,10), (2,B,20), (3,A,30), (4,B,20)`.

| Admitted operation | Exact result and limit placement |
| --- | --- |
| Project category, distinct, order category, output limit 1 | First page `[A]`, then `[B]`; duplicates across work/page boundaries stay suppressed |
| Count distinct projected category | `2`, not four entity rows or a sum of page-local distinct counts |
| Project `(category, value)`, distinct, count | `3`; equality covers the selected tuple, not category alone or hidden entity IDs |
| Group category, sum value, keep sums greater than 35, order sum descending then category ascending, output limit 1 | Complete groups are `(A,40), (B,40)`; first output page is `(A,40)` |
| Same grouped operation, input work budget 2 per advance | First advance is incomplete with no final output; it cannot apply the group filter/limit to prefix sums `(A,10), (B,20)` |
| Filter input value at least 20, then the same grouped operation | Only `(B,40)` survives; A sums to 30 after the row filter and fails the group filter |

Output limits apply after the selected projection/distinct or completed group
filter/order stages. An input-prefix limit, if supported later, must be an explicit
different operation. Admission must reject ambiguous stage combinations rather
than allowing method-call order to silently change this meaning. These examples
specify semantics independently of the delivered builder described in section 9.
The native witnesses vary work budgets 1–4, page completed results, and refuse
distinct-key/group capacity overflow without publishing a truncated answer.
Their four-entry finalization bound does not qualify production instruction or
byte limits. Builder method-order admission remains an implementation obligation:
row predicates and aggregate predicates must target explicit stages, while an
output limit must never become an input-prefix limit because of call order.

Optional aggregate inputs have a separate worked contract. For the six projected
values `[10, None, 30, 10, None, None]`, row count is `6`, present-field count is
`3`, and distinct present-field count is `2`. Projection DISTINCT produces
`[None, 10, 30]`: counting those result rows gives `3`, while counting their
present field values gives `2`. The fluent API must distinguish these operations
explicitly; SQL removal does not remove either capability.

Sum, average and extrema ignore absent operands. This input has sum `50`, minimum
`10`, maximum `30` and mathematical average `50/3`. Empty and all-absent inputs
yield zero field counts and no sum/average/extremum; a present zero yields
`Some(0)`, not absence. Carry total and present-value count across advances rather
than averaging chunk averages. The native example varies work budgets 1–6 and
uses an exact `u128` total for at most six `u64` operands, including totals above
`u64::MAX`. Its numerator/denominator pair is an oracle for average semantics,
not a selected public result type. Production numeric widening, decimal rounding,
overflow and grouped combinations still need type-specific qualification.

Absent group keys form one group; ignoring absent aggregate operands does not
discard that group or an all-absent group. A five-row witness produces
`(key=None, sum=40, rows=2, values=2)`, `(A, None, 2, 0)` and `(B, 0, 1, 1)`.
All three appear in completed output before filtering. An explicit completed
group predicate requiring a present sum greater than zero retains only the first.
The witness declares absent keys first; production ordering must remain explicit.

Remove SQL-only syntax, name/alias binding, literal parsing, statement lowering,
command caching and SQL-facing administration/formatting. Trace shared users
before excluding an underlying capability: comparison, expression evaluation,
projection and aggregation may still serve fluent queries. Origin in SQL work
alone is not evidence that a mechanism is SQL-only. Do not recreate a SQL AST or
compatibility layer behind the fluent builder.

Return bounded typed results that callers can iterate and transform with ordinary
Rust `.map()`. Use a common page container generic over its result type (`Page<T>`
conceptually), with normal iterator access. Entity reads return entities;
projections return projected records/tuples; ungrouped aggregation returns an
aggregate value; grouped pages contain keys and aggregates. Incomplete aggregation
returns an explicit progress outcome. Do not force these results into full entities.
The delivered result types are described in section 9; no engine callback subsystem is used.
Iteration must not hide cross-message fetching or discard page continuation.
Application mapping is outside query planning, bounds and persisted continuation;
mapping a page does not implement global filtering, sorting or aggregation.
Keep database predicates, ordering, grouping and distinct in the fluent operation.
Arbitrary predicate, sort-key, reducer or update callbacks are not part of this
initial contract. Callers construct updated values before submitting a batch;
the database validates them normally. No closures or captures are persisted.

Inline selection admits one column or two to four distinct columns from the queried
entity. The existing projection mask selects stored spans. Typed decoding assembles
tuples in caller order and the cursor binds that order. Frozen IcyDB `6d421e3`
also distinguishes projection order from physical order (`db/executor/covering/mod.rs`).
Here ordinary reads continue to validate the owner, including for an ID-only page.
The [installed projection comparison](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#typed-column-listing-on-pocketic-0273)
checked SQLite page boundaries for an indexed phase listing and a sparse variant.
Typed and named ID output each used 16 bytes per match and fetched the same owners.
Adding the typed ID and then the typed triple to the entity-plus-named build
added 1,836 and 2,675 uncompressed Wasm bytes respectively.

Schema inspection, query explanation and integrity checks may have Rust methods
where needed; SQL command forms are excluded. Ad hoc text
queries, SQL scripts and SQL catalog editing have no compatibility path. Adoption must
identify affected consumers/operators and accept their replacement workflows or
exclude them from initial adoption, accounting for application code added.

`make db` installs/updates the native `db` binary without launching it. The `db`
command provides interactive and scriptable schema inspection and bounded queries
(`db schema`, `db query --limit 2`). Schema output comes from the executable's
compiled contract plus durable admission/status, including fields and indexes;
it is not a second editable schema catalog. The CLI uses explicit commands and
options, not SQL or an arbitrary expression language. In the product, the Canic
adapter maps allowed requests into fluent operations under the same admission,
ordering, work/byte limits and continuation semantics as application callers.
No separate CLI planner or executor is permitted. Canic owns remote endpoints,
authentication and authorization; the database owns semantics. Surface partial
pages and refusal reasons explicitly and return nonzero status for failed scripts.
The current console reads only a labelled local synthetic fixture. Its `query`
command accepts Entry, Document or DecimalRow; omitting the entity retains the
explicit Entry default for existing demos, never a default inferred from schema
order. `aggregate` requires an entity and runs retained jobs. Each command's help
lists its supported fixture selectors; neither is a generic runtime query frontend.
Connecting to real deployments remains implementation work.

For the first query subset, support primary-key lookup, required index equality
or range lookup, composable bounded filters, projection, deterministic order,
page limits, grouping, distinct results and selected aggregates.
Choose a simple deterministic access rule before adding a cost model. An index
restriction is a derived optimization, not a second complete filter authority.
Residual truth semantics remain authoritative when an index covers only part of
a filter. Specify error precedence, null behavior and numeric comparison once.

Physical execution may specialize primary-key, index and bounded scan paths.
Share admission and continuation rules without forcing every hot loop through
one generic iterator framework. Reject unsupported or unbounded query shapes
explicitly; do not quietly fall back to an arbitrarily large scan.

Admit ordering only when the access path supplies the complete requested order
with its unique tie-breaker, or the entire candidate set fits an explicit sort
bound. Sorting a bounded prefix of a differently ordered index cannot establish
global order; refuse that shape when neither proof holds.

Accepted browsing contract:
keyset pagination over a total order with a unique tie-breaker, with documented
live-data behavior across calls; no snapshot-isolation claim. Bind continuations
to the database incarnation, schema/query/order and progress, and bound decoding.
If a cursor carries trusted progress or planner decisions, authenticate it or
revalidate all such claims. Treat application authorization independently on
every request. Inserts/deletes and updates to order or predicate fields are live:
a returned row moving beyond the cursor can repeat; an unseen row moving behind
it can be omitted; predicate membership can change. A tie-breaker gives no
at-most-once identity guarantee. This live behavior is accepted for browsing.
Exact enumeration, where required, needs a separate explicit contract; resumable
aggregation must not silently inherit browsing's duplicate/omission behavior.
For a page and its exact filtered total in one response, execute both terminals
under one synchronous session read guard. Apply the cursor only to the page.
The count has its own work budget and can refuse even when the page fits.
A later request acquires a fresh read boundary for both values.

Preferred bounded-scan response: return a possibly empty or partial page with a
continuation when work is exhausted. Only explicit completion ends enumeration.
Advance past the last fully processed candidate, including residual nonmatches,
not merely the last returned row. Count examined index candidates and fetched
rows separately. If a qualifying row cannot fit the remaining output bytes,
retain a position before it so the next page retries it; a row exceeding the
whole response allowance produces an explicit size refusal, not an endless
empty page or silent skip. These are the implemented progress/retry semantics.

The 0.22.2 [live-page witness](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#live-pages-across-writes-and-upgrades-0222)
combines both directions, changed ordering keys and predicate membership, inserts
and unchanged-schema upgrade. A plain tuple oracle fixes the expected repeats,
omissions and new matches independently of cursor/key decoding. One-candidate
pages and exact 16-byte projections prove sparse progress and retry after a
15-byte refusal; read/refusal calls preserve backing. It extends the native
update regression without adding snapshots, cursor state or a second executor.
A second installed case deletes the cursor row with its dependent, upgrades,
then reinserts the same primary/index key with a different payload and upgrades
again. The saved exclusive position continues to exclude that key, while a fresh
query sees the replacement. This preserves IcyDB's delete/reinsert visibility
lesson without its positioned journal-overlay retirement machinery.

Bound requests using visible limits: bytes, terms/depth, batch size, rows examined,
rows returned and work per continuation. A small query language should not need
an elaborate weighted accounting framework. A bound must stop work before the
protected resource is exceeded, not merely count afterward.

The synchronous `group_summary::<K, S, A>()` terminal returns one key, present
operand count, sum and average per group. S and A must name the same numeric
field. Their normal widening and rounding rules apply independently. Frozen
IcyDB `6d421e3`'s `grouped_fold/bundle/mod.rs` shares grouping across aggregate
slots. Here a single exact total and denominator suffice for all three results.
Finalization visits groups in canonical key order and checks each completed
result against the retained-state limit. Result ordering consumes that stream
to select output rows, including when the requested limit is already full.
Summary ordering accepts either key direction or an explicit count, sum or
rounded average. Equal measures retain ascending canonical key order. Sorting
precedes output limits and paging. A summary filter names count, sum or rounded average. Chained comparisons
are ANDed before ordering. A nonempty `filter_summary_any` clause accepts a
group if any of its measure comparisons succeeds. Each comparison uses the selected measure's result type and
participates in the existing eight-term limit. Retained summary jobs bind
the predicate measures and operands, both output contracts and the summary operation.
They checkpoint the existing grouped average's exact total and present count.
Both synchronous results and completed retained pages use the same group
finalizer, including range checks on groups beyond the requested page.
The finalizer encodes a sum or average comparison key only when a group filter
or ordering uses that measure. Count ordering compares the completed counts
directly. Group-key order comes from the accumulated map.
Scalar sums and averages require only the output record. Single-measure grouped
sums and averages also encode a comparison key when a result predicate or
aggregate-value ordering needs one.

### Constrained resumable aggregation

Aggregation must support bounded advancement across calls, not only refusal when
input exceeds one call's budget. Limit each advance's input work and bytes; also
bound total group cardinality, intermediate-state bytes, output size and the
number of retained jobs.
Resumption is not a promise of unlimited cardinality or arbitrary reducers.
Specify distinct-key retention and its interaction with aggregation separately.
Per-message bounds cover every phase: accumulation, finalization, group filtering,
aggregate ordering, materialization, invalidation and cleanup. Either cap group
state so finalization provably fits one message or advance it in bounded steps.

The operation has an explicit incomplete/complete outcome. Never present partial
accumulators as completed results; group filtering and aggregate ordering operate
on complete results unless a separately proved execution path can finalize groups
earlier. Page-local deduplication is not whole-query distinct. Completed output
may itself need bounded pagination and cleanup.

The 0.20 [retained-envelope witness](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#retained-aggregate-envelope-020)
qualifies selected count/sum/average finalization at 32 groups and filtered,
ordered output pages across upgrades. Job state now has its own 16 KiB bound,
independent of 4 KiB rows. Its numeric grouped DISTINCT workload completes with
32 values in each of 32 groups; a wider two-field tuple reaches the frame bound
at 790 values. These are encoding-dependent observations, not fixed value-count
promises. Smaller input chunks cannot bypass state exhaustion; refusal preserves
the checkpoint and cancellation remains available. IcyDB's
frozen exact-limit/duplicate and independent-byte-budget regressions supply the
invariants, without importing its resource framework. Costs and remaining
qualification gaps belong to the linked receipt. Retain one bounded checkpoint
per job; no spill, new allocation or job interpreter is introduced.

For a projection whose access path orders by the distinct key, product
`.distinct()` suppresses adjacent equal keys across pages without a retained
seen-set, following the earlier M0 witness. Residual predicates may vary within a duplicate class. The cursor records whether
a qualifying row in the current class has already been emitted. Prefer that direct path when its proof holds; it does not
remove the need for bounded retained keys or full collection for other admitted
DISTINCT shapes. The product also admits a bounded complete collection for ordered
projections whose duplicates are not provably adjacent, including varying filters.
It preserves first-match traversal order, returns no cursor and refuses rather
than returning partial output. For scattered duplicates across calls, retained DISTINCT can accumulate up to
255 tuples within its 16 KiB job frame and page the completed keys. The separate
exact DISTINCT count retains at most 32 keys.
Live ordered enumeration
still does not establish a frozen input for an exact count or aggregate.

Accepted 2026-11-14: use explicit source-change invalidation with a conservative
per-entity revision and bounded server-retained jobs. Even mutations unrelated to
the selected fields invalidate the job. Exact completed results are promised;
completion during continuous writes is not. Callers decide when to retry; do not
restart invisibly. Hours-long schema maintenance does not authorize query write
freezes. Measure observed completion under varied write rates without introducing
snapshot/versioned storage or accumulating over live pages that repeat/omit rows.

Committed row mutations advance the entity revision atomically with data/index
changes; refused/trapped mutations leave no revision advance. Restoring old values
still counts as change, reopen preserves its meaning, and intermediate aggregate
state writes do not invalidate the input. Prove these properties without adding
a change log or historical rows.

The first fixed grouped-sum probe supports this mechanism's exactness and retry
safety, but all five synthetic contended attempts invalidated (section 12).
Do not select it as a general completion guarantee. A compound application
calculation reading multiple entities needs a coherent boundary for all of them;
one entity's revision cannot certify the other reads. This does not add database
joins or authorize an aggregate write freeze.

Bind server-retained state to database/schema/query/algorithm identity and the
source boundary; advance accumulators and position atomically, and prove retries
cannot double-count. Canic checks caller permissions. Jobs have quotas and explicit
expiry; expired jobs cannot resume and cleanup is bounded. Resume after an upgrade
only when the executable explicitly supports the job's schema/algorithm identity;
otherwise refuse resumption and require explicit supported cleanup. Capacity
exhaustion returns an explicit failure with bounded cleanup, without automatic
spill into more stable storage.
The M2 retained-aggregate slice below selects concrete quotas and cleanup limits.
Persist no user closures. This is a focused
aggregation mechanism, not a general resumable-job framework or ordinary-write WAL.
Use application-neutral correctness/high-cardinality cases across varied write rates.

The product-level `make m2-contention` witness exercises a 96-row retained sum
with 12-candidate advances and controlled intervening writes. Unrelated-entity,
same-value, trapped and refused writes must allow completion. A source change
must invalidate without exposing a prefix total, including when a later write
restores the old value and the executable upgrades before resumption. Repeated
attempts under source writes may all invalidate; the caller explicitly cancels
each handle and starts a new attempt after a quiet interval. Completed output
retains its captured revision after later writes. These deterministic schedules
qualify the implemented contract, not a production write-rate distribution or
completion SLA. The witness reuses existing qualification endpoints and adds no
product mechanism; the historical M0 candidate remains separate evidence.

The [mounted grouped-count witness](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#mounted-grouped-count-under-interleaved-writes) qualifies the end of this interval. At a full retained chunk boundary, the scanner probes the range iterator for one more lazy entry. Exhaustion finalizes the job in that advance. Otherwise it checkpoints the last processed key and reads the next candidate on resume. The source revision must remain valid through the call that produces the completed groups. Writes to another entity in the same store can proceed between advances.

The 0.19 shared-capacity witness fills all 16 job slots with grouped sums,
grouped counts, grouped DISTINCT counts and an optional-field count on a second entity.
Three upgrades preserve progress and custody. A source mutation invalidates only
its unfinished jobs; completed groups keep their captured result, and the other
entity's jobs finish. Full-store refusal and stale query/handle operations preserve
backing bytes. Cancellation permits all slots to be reused, while bounded expiry
cleanup removes at most three jobs per call. This qualifies logical slot reuse,
not supplier allocation reclamation or a production throughput/completion SLA.
It reuses existing endpoints and adds no scheduler or durable representation.

IcyDB's frozen grouped/scalar token contracts (`6d421e3`,
`db/cursor/token/{grouped,scalar}`) preserve bounded continuation and query/authority
binding. The applicable lesson here is that a continuation cannot acquire a new
meaning after reuse or against another query. This independently written witness
checks IC DB's existing retained-slot generations and query binding; it does not
copy the token MAC, SQL/frontend layers or claim equivalent retained-job support
in IcyDB. See the [receipt](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#shared-retained-job-capacity-019).

A query's `retained()` builder selects a count, numeric measure, extremum,
grouped aggregate or DISTINCT enumeration. The typed operation owns its result
shape and uses the same planner for creation and resumption. `start` captures
the source revision. `resume` verifies the reconstructed operation and retry
sequence against the checkpoint. Grouped and DISTINCT operations accept
`page(size, after)` for completed output. Scalar operations expose only the
job lifecycle. This API choice requires no change to the stored job or cursor.
One `AggregateJobs` collection uses a
separate host-governed allocation, leaving the row manifest and codec unchanged.
Its versioned header admits the owned codec version and owns a fresh incarnation
and monotonic slot generation.
Only the current header (`ICAJ0001`) and current codec version admit the job
allocation. An older header returns `InvalidJob` before any write, including
when the allocation has no remaining jobs. Retained results and handles from earlier layouts
require their original executable. A host switching layouts must provision a fresh job
allocation with a fresh incarnation. Row storage is independent.
Internal envelope constructors reuse scalar encoding
with a byte budget owned by jobs; public row constructors default to 16 KiB.
At most 16 slots retain 16 KiB encoded bytes each; expiry is fixed at creation and
at most one hour after host-captured time. A job admits one million candidates;
each advance examines at most the fluent work limit (1–512). A first candidate may exceed the 64 KiB source row/key target to guarantee progress. Candidate bounds reserve room before another
fetch; neither this byte count nor the encoded-state cap claims total allocator
or traversal memory. Finalization of one count/sum/average is fixed-size and
output-bound. Job records use the cursor codec's own encoded-frame bound.
Expiry cleanup checks at most 16 frames before deletion; its caller limit bounds
removals, not examined slots. Lifecycle inspection borrows cursor/accumulator
slices through the same bounded frame decoder as resume; only resume materializes
owned bytes. The allocation has a 36-byte header, sixteen little-endian 16-bit lengths,
and sixteen directly addressed 16 KiB frames. Storage grows the allocation on demand.
A zero length releases the slot. Cleanup validates every occupied frame before
writing the directory once, leaving surviving frames in place. Freed bytes can
be overwritten on reuse and remain physically present until then.
The borrowed frame inspection follows frozen IcyDB’s scalar-view ownership
principle at `6d421e3`. Slot layout belongs to IC DB.
The 0.20 envelope witness exercises invalidation,
cancellation, interrupted cleanup and slot reuse with all 16 jobs near their
frame bound, including a maximum-size expiry cleanup. This establishes selected
logical progress/rollback and costs, not physical shrinking or general allocator reuse.
On Storage 0.78.8 the [fixed-slot comparison](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#fixed-slot-job-cleanup) measured 8.13M cycles for the full warm sweep, down from 30.49M with the map layout.

Re-admit the caller's fluent query on each advance. Bind the exact database/schema,
access path, predicates, source entity, numeric operation, operand/result type and
algorithm version; resource budgets can change. Persist only this binding, captured revision,
expiry, phase, sequence, progress position/counters and exact count/accumulator.
Do not serialize another query AST or expose a prepared-write handle. Sequence
zero begins advancement; an older sequence reads the current saved state and a
future sequence refuses. After resume admission, only a running job at its current sequence executes a bounded chunk. Scalar and grouped jobs use the same scan and checkpoint path. Mutation of cursor and accumulator is one record write
inside the enclosing message's rollback boundary. Decode/validate result output
before persisting completion. Arithmetic/output refusal preserves the checkpoint.
On the current job-store format, a successful retry or completed-page read at
the saved observation time skips the record write when the sequence also stays
the same. A later observation is persisted even for completed jobs to enforce
clock monotonicity.

Average reuses the retained exact total and present count; divide and round once
at completion to the result record's declared Decimal scale, nearest with ties
to even. Never average page means or round a partial total. Sum and average have
distinct operation tags even when their Decimal result shapes match; the original
sum binding stays unchanged. The one-million-candidate cap still bounds signed
128-bit totals plus 28 scale digits inside I256. An unsigned scale-up overflow
cannot yield an i128-fitting result after division by at most one million.
These arithmetic bounds extend the synchronous proof without adding another
accumulator, schema representation or durable format. Synchronous scalar, grouped
and retained numeric queries share one owner for result admission and selection
of the source fields to inspect.

Retained scalar minimum/maximum reuse synchronous exact projection admission,
comparison and strict winner replacement. They persist only the winning record
bytes; the existing outer count is a zero/one presence marker. Resume validates
that marker, optional presence and complete value framing before reconstructing
the ordered comparison key. No durable duplicate key or universal value tree is
added. Distinct operation identities prevent switching minimum/maximum or numeric
terminals; existing identities and payloads are unchanged. State must fit the
complete 16 KiB job envelope even for a provisional winner. The output budget
applies only at completion, allowing a smaller final minimum to replace a large
provisional one. Empty/all-absent input yields `None`; source changes, retry,
expiry and cancellation use the shared lifecycle. Scalar value finalization and
save are shared with sum/average. Synchronous and retained scalar value queries
admit the encoded output size before decoding the caller's result record.

`retained().group_min::<KeyRecord, Record>()`
and matching maximum terminals extend the same winner contract to groups.
Persist canonical key-record order, a presence tag and the present winner bytes;
reconstruct both comparison keys on resume. The outer count records how many
groups have a winner. All-absent groups remain with `None`; required operands
cannot restore a winnerless nonempty group. Scalar/grouped winner validation
shares full presence/value framing checks. Restore borrows the winner bytes
from the checkpoint during validation and copies the validated record into
the reducer. Grouping and operand records may
overlap; operation, key, operand and complete selection bind the job. New grouped
extrema identities preserve all existing payloads and identities. Start/resume
and output pages share grouped numeric machinery. The 32-group/16 KiB complete
job bounds apply before output selection, including groups later excluded.
No extra allocation, durable comparison-key copy or output cache is introduced.

Retained grouped row counts use the same grouping table, projection admission,
comparison codec and completed-output selection as synchronous `group_count`.
Their payload stores key-record bytes and counts in canonical comparison order;
resume reconstructs and validates comparison keys, strict ordering and total count.
No duplicate durable comparison keys or separate grouping executor are added.
The `retained().count_field(field)` and
`retained().group_count_field::<KeyRecord>(field)`
terminals reuse synchronous presence admission and the same count checkpoint.
They accept any stored top-level type and count present empty values; zero-count
groups remain present. A field-count identity binds the field name even when
required, independently of ordinary row counts. Existing identities and encoded
payloads stay unchanged; no durable field registry or extra state is added.
This retains the null-exclusion lesson in frozen IcyDB `6d421e3`'s
`value_reducer/tests::count_ignores_owned_and_borrowed_nulls` through IC DB's
existing validated field spans, without a universal value conversion.

All three scalar count terminals use the same job admission, revision check,
advance and save path. The selected input determines the reducer and job identity.
Retained scalar DISTINCT counts share synchronous tuple-projection admission and
the exact comparison-key set. Persist a sorted set of at most 32 keys inside the
16 KiB whole-job frame, with a separate algorithm identity. On resume,
validate full typed key components using the owned key codec, optional tags,
strict ordering, set cardinality and the outer count. No original projected rows
or duplicate key representations are retained. Empty input counts zero; all-absent
tuples count once. This intentionally differs from frozen IcyDB `6d421e3`'s
`grouped_distinct/aggregate/tests` distinct-field null exclusion: the product
terminal counts tuples, preserving its synchronous semantics. The equality/key
codec is shared; no universal value dispatcher or second DISTINCT executor is added.
Keys seen in earlier steps remain in the set. State/output refusal preserves the
checkpoint, and source revision changes invalidate unfinished work as for counts.

Retained grouped DISTINCT counts use the same grouping table and key-set codec.
Persist each group key record followed by its nonempty sorted distinct set; sum
set cardinalities in the outer progress count, bounded by examined input. Groups
have independent 32-key limits and a separate 32-group cap; the existing whole-job
16 KiB limit covers all sets together. Transient accumulation retains the shared
group-state allowance. Bind both projections (including overlapping fields) and
completed-group selection under a grouped-DISTINCT algorithm identity. Group keys
are reconstructed as before; scalar key-set bytes and prior job identities remain
unchanged. Empty input completes with no groups, and an all-absent tuple contributes
one. Finish all input before filtering/order/limit, using the same output conversion
as other grouped counts. The frozen IcyDB completed-group selection distinction
still applies; this adds no parallel DISTINCT routing or generalized job engine.
The job-frame codec owns bounded opaque accumulator bytes; each admitted operation
owns its payload validation. Existing scalar payload bytes and bindings stay valid.
New grouped payloads have an independent algorithm identity; executables without
that algorithm cannot resume them. This is not a promise that older executables
can interpret or clean up newly introduced payloads.

Retained grouped sums/averages extend the same payload with each group's exact
32-byte numeric total and present count. Reuse scalar numeric identity for operand,
operation and result type/scale under a separate grouped-numeric algorithm identity;
existing scalar and grouped-count identities/bytes stay unchanged. Reuse the same
numeric restore validation and grouped result conversion as existing terminals.
All-absent groups retain zero count/total and complete as `None`; empty input
completes as an empty vector. Average divides by each group's present count and
rounds only at completion. Finalize all groups before selection: an excluded
overflow still refuses without saving partial progress. Retain IcyDB `6d421e3`'s
null-exclusion and typed-overflow lessons from `value_reducer/tests`, with IC DB's
already selected I256/U256 totals and declared-scale rounding rather than its
universal `Value` coercion path. This adds no arithmetic engine or job collection.

The retained grouping envelope is 32 groups inside a separately bounded 16 KiB
whole job frame, including cursor and metadata. It is deliberately smaller than
the synchronous 128-KiB group-state envelope. Large key/group combinations refuse
instead of spilling; output filtering/limits cannot conceal that refusal. Per-step
scanning still uses the shared bounded in-memory grouping allowance. Encoding the
checkpoint, finalizing/filtering/sorting at most 32 groups and converting output
must all succeed before persistence. Output refusal preserves previous progress.
Group predicates, order and output row limit are mathematical result selections,
so they bind the job; work remains adjustable and the engine owns the output allowance. Return only
complete selected groups. Larger retained-state envelopes need separate evidence.

Retained grouped resume methods return `GroupPage { rows, next }` for row/field/
DISTINCT counts, sums, averages and extrema. This deliberately replaces the earlier vector result;
callers map `rows` while retaining `next`. Without a page request, the full selected
result must fit as before. `.page(size, after)` is a resume-only modifier:
page size 1–32 can vary, while `limit` continues to cap the
entire selected result. Finalize all groups, filter and order before slicing; a
hidden overflow still refuses. Empty input has empty rows and no continuation.
Byte exhaustion returns a partial page and a position before the unreturned group;
if the first group cannot fit, refuse `RowTooLarge` without changing progress.

`GroupCursor` is a fixed 30-byte logical cursor containing the job handle and an
ordinal in the completed selection (up to 32 groups or 255 distinct keys). The `GP1` prefix identifies the cursor format. A caller with an admitted completed job can request its first page again. Prior-format job storage requires the original executable. Frozen IcyDB `6d421e3`, `db/cursor/token/codec/mod.rs`, likewise checks the transport version at decode. IC DB binds the ordinal to its completed job. Validate framing, job identity,
completed phase and result bounds. Query admission still verifies the job's bound
semantics. A caller can edit a position to skip rows, but cannot change results or
advance input; host authorization remains separate. First-page requests can advance
input normally; a continuation cannot bypass unfinished accumulation. Completed
results stay fixed across later source writes, retries and supported upgrades.
Expiry/cancellation still apply. Recompute the bounded finalization on each page,
without a durable output cache or page position. Existing job formats and identities
remain unchanged, and first-page finalization/output refusal preserves progress.

Running jobs explicitly invalidate on a source revision change, including on a
replayed request. A completed result keeps its captured boundary despite later
writes, until expiry or cancellation. `cleanup_expired` examines at most 16 slots
and removes at most its requested 1–16 jobs, preparing all refusals before deletion.
There is no implicit cleanup on capacity refusal, and generation checks prevent
stale handles from affecting reused slots. Unsupported store formats refuse intact;
schema/algorithm/query mismatches refuse resumption. A known-format incompatible
job remains cancellable/expirable independently of database admission. Future format
changes need an explicit recovery/cleanup rule. Logical deletion does not imply
physical shrink; no storage-supplier size-class optimization is introduced.

The 0.18 `make m3-jobs` Wasm witness combines these rules with the maintenance
gate: running and completed jobs stay inaccessible while source admission is
closed, but supported job cancellation/expiry cleanup remains available even when
the executable cannot resume that maintenance version. After supported maintenance
cancellation restores unchanged source data, an unexpired job can resume its
original checkpoint. This does not transfer jobs to a published target or bypass
schema/algorithm identity; the [qualification receipt](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#retained-jobs-during-maintenance-018)
records the selected lifecycle.

Native and Wasm publication regressions additionally check an unchanged entity whose
rows and numeric revision match across cutover: source cursors and running or
completed jobs refuse against the target's schema/incarnation binding without
changing backing. Known-format jobs remain independently cleanable; fresh target
jobs work after reopen. The Wasm case traps publication, compares complete stable
backing and upgrades during copying, after publication and after cleanup. It
reuses the whole-database fixture with one private job/cursor endpoint; no product
mechanism or host routing state is added. This qualifies refusal and cleanup, not
job transfer. It retains frozen IcyDB `6d421e3`'s continuation-semantic binding
lesson (`db/cursor/signature.rs`) using the existing schema/incarnation checks.

The M0 fixed grouped-sum probe supplies the atomic revision/progress and retry
precedent. Frozen IcyDB `6d421e3`'s `grouped_fold/count/window` and
`grouped_fold/generic/page_finalize` distinguish completed-group filtering/paging
from accumulation; keep that distinction without copying their `Value`, projection
or route machinery. The product reuses its existing scanner and exact reducers.
`make m2-jobs` qualifies completed-group pagination and
scalar/grouped count, DISTINCT count, sum, average and extrema jobs.
The CLI's `query` selectors remain synchronous. `db aggregate Entry` demonstrates
retained counts, present-field/DISTINCT counts and min/max/sum/avg of amount,
optionally grouped by category. Document adds row/note/priority counts, DISTINCT
notes, note/priority extrema and priority/score sums, optionally grouped by
`entry_id`, with `--entry-id` filtering source rows. DecimalRow exposes row,
present-field and DISTINCT counts
and required/optional Decimal min/max, sums and averages, optionally grouped by `zone`,
using the synchronous console's scale-2 result records. Counts retain Nat64
thresholds and include one absent DISTINCT value while excluding absence from
field counts. These adapters reconstruct typed fluent queries on
each update call, displays explicit progress and follows completed-page cursors.
`--min`/`--category` filter source records; `--group-min`/`--group-max`/`--group-order` and the
total `--limit` select complete results. The response-only `--page-size` cannot
truncate input or change the bound total selection. Synchronous and retained
console paths share entity-specific filters and exact typed threshold admission.
Each bound is limited to 64 UTF-8 bytes. Numeric bounds parse directly into the
selected result type; engine admission enforces range and declared Decimal scale.
Grouped note extrema accept literal Text, including empty strings, with the
product's exact byte ordering. No normalization or absence sentinel is introduced;
range predicates exclude absent results. Text bounds bind retained jobs just as
numeric bounds do, and changing either bound refuses resumption intact.
Signed and fractional inputs never pass through floating point or rounding.
The optional lower/upper bounds compose inclusive engine predicates before
ordering, limiting or paging. Both operands are validated; an otherwise valid
inverted range selects no groups, without an adapter-side shortcut.
The fixture uses a 60-second expiry and a 32-call host bound, then explicitly
cancels on success or refusal. It computes no aggregate locally and never silently
restarts. The `retained-console` feature shares host job-store custody with the
rollback witness while excluding fault controls; normal record/performance builds
retain their independent feature selection. Production endpoints remain Canic-owned.

## 6. Writes, commit and recovery

A mounted batch can stage a caller-selected page of 1 to 512 verified owners from a complete secondary
index with an equality on its leading field. A full page probes the next key
in the same iterator to prove exhaustion of the prefix. Selection and capacity
checks precede appending deletes. The caller commits, and a subsequent call
restarts at the prefix after rechecking application eligibility. Concurrent
inserts between calls can extend the work. Pending batch writes are outside
the read view. The existing final-state strong-reference check decides whether
a parent delete can commit. The [frozen reverse-delete tests](https://github.com/dragginzgame/icydb-legacy/blob/6d421e3601a3d71e42af23ea5fe6b168cb6ef2ac/crates/icydb-core/src/db/relation/reverse_index/tests/delete_validation.rs)
also require owner identity and bounded reverse effects. Page selection delegates
integrity enforcement to the existing commit path.

A single-row session insert may select one generated unique key type as its conflict target.
Preparation derives that key from the input and validates any existing index owner.
Only that conflict may produce `AlreadyPresent`. Other key conflicts and invalid
references still refuse. A skipped insert publishes no rows, indexes, count or revision.
Input preparation can consume a generated ULID even on replay.


Prefer no database-owned WAL for ordinary writes. Prove the message rollback
boundary instead of introducing durable batch records, replay, checkpointing or
log retirement. This choice is conditional on the M0 Wasm/supplier evidence;
removing SQL is not its justification.

Primary-key upsert chooses insert or replace from the stored row read during batch preparation. It takes a complete entity, assigns managed times from the batch clock on insert, and preserves stored times on an identical retry. Secondary unique conflicts and final-state reference checks use the ordinary batch rules.

Insert, upsert, replace/update and delete lower into one concrete prepared batch of row
and derived-index changes. Read required current rows once, validate types and
constraints, calculate changes, then commit. Distinct user commands retain their
semantics. Preparation borrows the database immutably. Application consumes the prepared removals and writes, with no recoverable error after mutation begins. Frozen IcyDB `6d421e3`, `db/commit/prepare/mod.rs`, separates preparation from application for its commit markers. IC DB prepares in memory and relies on IC message rollback.

A changed row retains each index entry whose complete key and owner stay identical.
Preparation still admits all new keys and checks the stored owner of every old
entry. A retained unique value stays occupied throughout final-state validation.
Field-only edits still advance the entity revision. This adopts frozen IcyDB’s
unchanged-membership rule while retaining IC DB’s existing-owner check.
[Legacy mutation planner](https://github.com/dragginzgame/icydb-legacy/blob/6d421e3/crates/icydb-core/src/db/index/plan/mod.rs#L270) ·
[Matched Document edits](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#document-replacement-costs).

Each entity's existing metadata record holds revision and row count together.
Preparation checks the final net insert/delete delta once per changed entity;
replacement leaves count unchanged and a no-op leaves both values unchanged.
Count overflow refuses with `Limit`; underflow or missing/malformed metadata
refuses with `Corrupt`, before mutation. Commit publishes both values with rows
and indexes, adding eight payload bytes per entity and no extra metadata key or
write per changed entity. Copy targets start at zero and private inserts rebuild
their counts; validation requires source/target agreement for the current
key-preserving transition. No online count builder or ordinary-write journal is added.

**Maintained-count design review (2026-11-16).** The reason for this metadata is
to make whole-entity cardinality available without work proportional to the row
population, under the IC's per-message execution bounds. The invariant is
`count(E) = number of live primary rows of E`: initialization establishes zero;
the only live mutation owner applies the final presence delta atomically; copy
inserts rebuild target counts through that owner. Cancelled targets and retired
sources may be physically cleaned without maintaining counts because they cannot
serve ordinary access. Cardinality metadata has one count per declared entity. A store admits up to 256 entities. The mechanism has no fixture entity, field,
population threshold, supplier-node assumption or measured-query special case.
Measurements assess its cost; they do not establish its correctness or justify
extending it automatically to filtered counts.

Read-only review of frozen IcyDB `6d421e3` found the same core behavior in
[`EntityCardinality` and its write/reopen tests](https://github.com/dragginzgame/icydb-legacy/blob/6d421e3601a3d71e42af23ea5fe6b168cb6ef2ac/crates/icydb-core/src/db/data/store/tests.rs),
and a separate [metadata-only exact-count terminal](https://github.com/dragginzgame/icydb-legacy/blob/6d421e3601a3d71e42af23ea5fe6b168cb6ef2ac/crates/icydb-core/src/db/session/query/exact_count.rs)
that refuses unsupported shapes or unavailable evidence without scanning. Its
journaled store combines a validated durable generation with post-watermark
overlay deltas. Those mechanisms solve real visibility/recovery obligations.
The [0.230 closeout](https://github.com/dragginzgame/icydb-legacy/blob/6d421e3601a3d71e42af23ea5fe6b168cb6ef2ac/docs/design/archive/0.230-durable-exact-cardinality-generations/0.230-closeout-audit.md)
records a critical cache shortcut that bypassed durable identity/readiness proof,
and a schema-publication gap that exposed stale counts. Retain the one-authority,
no-partial-as-exact lesson; IC DB's single live state, closed maintenance and
same-message commit remove the need for those overlay/fold mechanisms.

This is not a universal database optimization: snapshot visibility can require
different counts for concurrent transactions, as documented for
[InnoDB](https://dev.mysql.com/doc/refman/8.4/en/aggregate-functions.html).
Adding snapshots, deferred writes, online rebuilding, bulk import or another live
mutation path must re-establish the count invariant and admission boundary.
Metadata counting is not an integrity scan or a guarantee about later messages;
arbitrary well-formed metadata corruption remains undetected by that read alone.
Future prefix counts need their own state-size, write-fan-out and invalidation
contract. The 0.19 mixed-history witness now checks accumulated inserts, replacements,
deletes, unique exchanges and reference changes against independent maps, followed
by upgrade and maintenance. It retains IcyDB's final-batch uniqueness lesson from
[`index/plan/unique`](https://github.com/dragginzgame/icydb-legacy/blob/6d421e3601a3d71e42af23ea5fe6b168cb6ef2ac/crates/icydb-core/src/db/index/plan/unique/mod.rs):
a value released in the complete intended batch must not block its new owner.
This is independently implemented qualification, not copied executor code. No
journal overlay, reverse-reference subsystem or optional-count cache is added.
The [mixed-history receipt](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#mixed-history-qualification-019)
owns its small envelope; broader workloads are still needed for general claims.

The initial API uses reads of current state followed by one explicit atomic batch
within the same synchronous message. It has no general transaction closure or
read-your-own-staged-writes context. Crossing a message boundary between reads
and submission does not preserve the read assumptions.

Retain reference existence checks and restricted deletion. Validate these against
the intended final batch state; dependent changes are explicit batch commands.
Automatic recursive cascades are excluded initially, and finite batch/fan-out
limits apply to explicit dependent writes.
Every enforced reference needs bounded target-existence and reverse-reference
checks, normally through a maintained ordinary index. A target delete must account
for references deleted/repointed in the same batch, then detect any surviving
reference without an unbounded scan. During read-only preparation a failed
lower-bound lookup proves that no key lies between its search prefix and the
first physical key returned (or the end of the map). Reuse that single interval
only if the entire next prefix falls inside it. A boundary key matching the new
prefix must still be examined. The proof expires before mutation. A mapping's reference to an existing user
does not require every user to have a mapping; declare that inverse requirement
separately if needed. Nested stored containers do not automatically gain enforced
member references; qualify the explicitly supported reference locations.

Implemented contract: ordinary recoverable refusals occur during preparation.
Decode within bounds, read current records, and validate the complete intended
mutation set before persistent mutation. Then synchronously apply every row,
index and necessary allocator change without external calls. After mutation
starts, complete or trap the enclosing message through the proven rollback
mechanism; never return a partial `BudgetExceeded`. Keep preparation internal to
this operation, with no public prepare-now/commit-later handle.

IC DB transfers the admitted, sorted set of distinct physical keys to Storage
0.80.0's `remove_many`. Storage returns the actual removal count. A mismatch
traps the enclosing message before IC DB publishes row and index writes. This
keeps physical removal in Storage and final-state admission in IC DB. Storage 0.80.0 groups up to 32 physical deletions per tree transaction.
The enclosing canister message supplies rollback across those transactions. The
[earlier qualification](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#experimental-sorted-bulk-removal) records the 0.78.9 adapter and prototype.

Preparation establishes structural bounds on encoded bytes, mutations, index
fan-out and peak memory. Remaining commit failures must roll back. The
[IC message execution contract](https://docs.internetcomputer.org/references/message-execution-properties/)
provides message rollback on traps, not on normal application error returns.
A database success is not an independently durable commit:

| Surrounding application behavior | Contract outcome |
| --- | --- |
| Batch succeeds; message completes normally | Effects persist |
| Batch succeeds; later code in the same message traps | Batch rolls back too |
| Batch A succeeds; B is refused; application normally returns an error | A can persist |
| Batch succeeds before an inter-canister call; later callback traps | Earlier execution's effects remain |

A commit-time trap also rolls back earlier application work in that message.
The Canic adapter must preserve this boundary, not translate an abort into normal
success or error return. Selectively undoing a batch while preserving earlier
message work is outside this contract. Audit history or change feeds, if selected,
need their own requirements; neither is supplied by the migration progress record.

The public cross-record example is one `batch(insert parent, insert dependent)`
(conceptual API), with authorization and stable IDs supplied by the application.
Separate successful database calls do not form one application transaction.

Atomicity alone does not define valid batches. The implemented batch semantics are:

| Interaction | Required result |
| --- | --- |
| Multiple commands for one entity/primary key | Refuse |
| Two mappings claim one principal | Refuse |
| Multiple absent values in an explicitly present-only unique index | Accept; retain separate reference checks and omit only that unique-index entry |
| Release/acquire or exchange unique values across distinct rows | Accept if complete final-state uniqueness holds |
| Create user and mapping | Accept if final-state constraints hold; a mandatory mapping per user is a separate declared constraint |
| Delete user leaving its mapping | Refuse under the selected mapping constraint |

Validate interactions against the complete intended result, not independently
against unchanged storage. An in-memory mutation set may suffice; it does not
justify a durable overlay. Product native/Wasm witnesses qualify these semantics
through the selected supplier; section 9 records their limits.

The original fixed M0 batch witness passed these cases (section 12). It stages
at most eight commands in memory, validates changed mappings against final users
and final principal ownership, then removes all touched old index entries before
installing the new rows/indexes. A reverse `(user, mapping)` index permits restricted
deletion to skip mappings deleted/repointed in the same batch. Each skipped old
reference consumes a distinct batch command, so at most the batch bound plus one
candidate is needed to find a surviving reference or exhaust the range. Newly
created references to a deleted user are refused during final-state validation.
This argument relies on maintained index integrity; corruption is not permission
to ignore a reference. The witness qualifies these fixed semantics, not generic
constraint generation, nested references or production resource envelopes.

Product failure probes establish selected uses of IC execution rollback through
IC Storage. If a new supported workload exposes a gap, name that failure before reconsidering a
database-owned commit mechanism and its replay/visibility/retirement owner. Do not
copy IcyDB's canonical/live/tombstone/provenance layers first or remove existing
IcyDB protections. Native tests alone cannot prove IC message rollback.

This establishes disciplined use of IC rollback, not independent
cross-collection transactions supplied by IC Storage.

Malformed stored bytes fail closed through bounded fallible decoding. Recovery
must distinguish incomplete current-contract work from corruption and unsupported
formats. Integrity inspection reports inconsistency; it does not silently repair
business data. Runtime metrics and errors expose actionable state without becoming
another persisted authority or a large mirrored diagnostic taxonomy.

### Generated integer identity

A required primitive Nat32 or Nat64 primary key can opt into a store-local,
entity-local sequence. As in frozen [IcyDB numeric identity](https://github.com/dragginzgame/icydb-legacy/blob/6d421e3601a3d71e42af23ea5fe6b168cb6ef2ac/docs/contracts/IDENTITY_CONTRACT.md#10-generated-numeric-identity),
issuance starts at one, lifetime exhaustion refuses and deletion never releases
IDs. IC DB adds the opt-in policy to the schema fingerprint. The entity metadata
record appends one little-endian u64 high-water mark to revision and count only
for participating entities. Publication uses the ordinary prepared batch and IC
message rollback. Preparation checks each proposed ID against the next committed
value, including earlier inserts in the same batch. Applications can use the
provisional key for references and must rebuild a stale batch after a conflict.
Key-preserving schema copy admits unchanged identity policies, carries the
source counter even for an empty table, and checks it before publication.

## 7. Capability scope and exclusions

This table records product scope, not implementation completeness. Section 9
owns current delivery status and gaps. Accepted capabilities justify work without
a current application caller; review items require a concrete contract decision,
not automatic inclusion or removal. Nothing here authorizes changes to IcyDB.

| Responsibility | Accepted disposition | Admission or preservation witness |
| --- | --- | --- |
| Durable structured records and stable IDs | Initial | Write/reopen and exact application ID preservation |
| Primary-key and unique secondary indexes | Initial | Duplicate batch refusal and row/index agreement |
| Attribute-based schema and fluent access | Retain familiar authoring style | Compiled contract and typed helpers; no required Canic endpoints |
| Runtime-selected filters | Required through fluent composition | Runtime operands and supported predicate combinations share bounded admission |
| SQL SELECT/mutation syntax and separate dynamic frontend | Excluded by accepted fluent-only scope | Identify affected callers and accepted replacement workflows |
| SQL DDL and general runtime catalog editing | Excluded | Schema defined in code; supported changes use explicit maintenance |
| Joins and window functions | Excluded | Fluent admission exposes no such operations |
| Explicit schema transformation | Initial persistence journey | Interruption, resume, cutover and cleanup witness |
| Online constraint/index activation | Excluded from the selected maintenance contract | Indexes and constraints validated before maintenance cutover |
| Ordinary-write WAL/replay | Omitted from synchronous bounded writes | Product Wasm rollback covers selected row/index/allocator failures; qualify new envelopes |
| Durable migration progress | Required | Exact transformation resumes; chunk data and progress commit together |
| Relations and referential actions | Reference validation and restricted deletion; explicit dependent batches | Final-state constraints hold; no automatic recursive cascades |
| Broad types, composite keys and nested collections | Retain accepted authoring surface | Exact codecs, limits and supported query semantics; concrete reason required for cuts |
| Optional fields, defaults and managed timestamps | Retain with explicit semantics | Insert/update/old-row decode agree; no ambiguous omission |
| Expression/prefix/partial indexes | Review against broad fluent scope | Representative query plus ordering, bounds and maintenance proof |
| Projection and composable predicates | Required fluent capabilities | Typed results and consistent bounded filtering |
| Grouping and distinct results | Required fluent capabilities | Defined equality/null behavior, complete results and bounded high-cardinality execution |
| Multi-field grouping, count/sum/min/max/average, group filtering and aggregate ordering | Required baseline | Defined empty/null/overflow behavior and independent result oracle |
| Resumable aggregation | Required, explicitly constrained | Input consistency, bounded state/work, retry-safe advancement and cleanup |
| Computed expressions and richer ordering | Review for fluent usefulness | Retain useful bounded behavior; exclude SQL-only machinery |
| Exact-count acceleration and query caches | Defer optimization | Measured benefit with invalidation cost included |
| Pagination | Initial explicit live-data contract | Stable order, tamper/refusal and inter-page mutation cases |
| Resumable bulk mutations | Defer ordinary API | Work cannot fit a bounded batch; select explicit semantics |
| Cross-canister transactions/replication/sharding | Application/infrastructure owned | No distributed atomicity claim from local batch success |
| Memory allocation and raw collections | IC Storage owned | Checked ownership and actual supplier guarantees |
| Result mapping | Ordinary Rust iteration over bounded results | No engine callback hooks or hidden page fetching; preserve continuation |
| Endpoints, guards and lifecycle composition | Canic adapter owned | Direct library use and separately composed Canic endpoints |
| Wasm build and PocketIC infrastructure | Build mechanics, upstream client and prepared external launcher | No duplicate provisioning/cache/server manager |
| CLI/schema inspection and queries | `make db` installs; `db` runs | Thin no-SQL client, shared fluent semantics, bounded output, Canic-owned remote integration |
| Integrity/error/metrics reporting | Optional standalone or host-owned heap counters for synchronous fluent queries, commits and retained job calls | Successful synchronous results report work and encoded bytes. Query-message observations expire at message end. See [recorder scope](../guides/runtime.md#observe-database-operations). Optional [failure logs](../guides/runtime.md#read-operational-logs) use the same operation boundaries and one bounded standalone or host-owned destination. |
| Old formats, cancelled plans and compatibility aliases | Historical research only | Unsupported bytes rejected intact; no legacy read path |
| Historical implementation-shape tests | Do not port mechanically | Retain requirements and independent semantic oracles |

## 8. Qualification strategy

Keep experiments in an independent qualification workspace when authorized.
Use small native/Wasm probes, not a prototype universal database framework.
M0 established entry contracts and mechanism feasibility with small representative
examples. The questions below continue to guide qualification as the product grows;
they are not an uncompleted prerequisite to starting implementation or a second
engine to build. Full supported combinations belong to the delivered M1–M3 engine.
Prove one migration's data/progress boundary and one representative resumable
aggregate; do not build general migration or grouped-query engines in qualification.

1. **Commit boundary:** use the actual Wasm environment and selected supplier;
   inject failure before, between and after row/index/allocator mutations. Contrast
   normal error returns with traps and exercise section 6's composition and
   intra-batch cases, reference validation and restricted deletion. Independently
   inspect allocator metadata and index entries,
   not just reads through the writer's own lookup path. Establish whether the
   bounded contract can dispense with an ordinary-write journal.
2. **Schema authority:** qualify the compiled-schema/minimal-manifest candidate
   for unchanged reopen, changed declarations, unsupported
   formats and interrupted installation. Prove that generated metadata cannot mask
   missing/corrupt format metadata, and that source decoders remain available for
   the selected maintenance recovery. Specify the retained type-operation matrix
   and probe a few cross-operation boundaries; qualify the full matrix in M1–M3.
3. **Maintenance:** select a representative encoding change and index rebuild
   that expose retained storage and constraint obligations. Interrupt every
   progress/cutover/cleanup boundary; test cancellation and source executable A's
   refusal while frozen. Interrupt B, install B-prime with the same target schema
   but a different transformation identity, and require refusal without mixed
   results. Inject failures between chunk data and progress writes and prove
   both revert together. Test target uniqueness collisions across chunks, complete
   dependency validation, source preservation and allocation reuse on a second
   migration. Exercise prolonged maintenance, capacity refusal and restart recovery;
   hours of downtime are accepted, but unbounded individual messages are not.
   Separately test upgrade-hook traps and multi-message transformation recovery:
   [atomic executable upgrades](https://docs.internetcomputer.org/references/ic-interface-spec/management-canister/)
   do not supply atomicity for an entire multi-message database transformation.
4. **Query contract:** derive cases from the retained capability matrix, with
   fluent operand validation and an independent result oracle. Prove ordering admission,
   sparse-filter empty/partial-page progress, output-byte retry without skips,
   and insert/delete/order-field/filter-membership changes between pages.
   Include grouping/distinct cases with repeated keys across work/page boundaries,
   nulls, empty input and high cardinality; prove result completeness or refusal.
5. **Resumable aggregation:** use one small grouped aggregate across bounded
   advances with an independent oracle. Probe revision invalidation first, including
   row/revision rollback, value restoration, reopen and self-invalidation avoidance.
   Exercise representative writes to distinguish exactness from completion.
   Bound finalization/order/materialization as well as scanning. Define replay,
   cancellation/expiry and upgrade contracts; probe the selected state/progress
   mechanism now and qualify the full aggregate family during M2.
6. **Composition and size:** compare an empty host, a small typed-record workload,
   varied representative entity/index sets, and those workloads through the Canic
   adapter. Vary entity count, fluent-chain shapes, application mapping closures and
   endpoint count independently; attribute incremental Wasm costs to each.
   Confirm ordinary result mapping does not instantiate another executor. Reuse
   applicable IcyDB performance evidence and target remaining uncertainties.

New evidence may still disprove a selected mechanism. In particular, do not
assume IC Storage supplies cross-collection transactions or that a maintenance
copy fits the real storage budget. Evidence precedes the implementation choice.
Prove progress separately from safe rollback: selected insertion, growth and
reclamation primitives must fit the advertised message envelope. Repeatedly
trapping safely on the same oversized operation is not successful continuation.

## 9. Delivery and deletion gates

M4 and M5 were reviewed on 2026-11-24. The M2 and M3 rows retain the 2026-11-22 review and M0 and M1 the 2026-11-17 review. Passing a selected
workload establishes that contract and envelope, not every combination in the
retained capability scope. Later detail explains the implementation and evidence.

| Milestone | Delivered and checked | Remaining boundary |
| --- | --- | --- |
| M0 — Scope and feasibility | Entry review accepted; mechanism probes established the chosen write, schema, query and recovery contracts | Historical probes remain scoped evidence, not product qualification |
| M1 — Persistent records | Attribute schemas, owned codecs, broad stored types, indexes, final-state batches, scalar references, bounded lists of target IDs, direct record-member references, defaults and managed timestamps; reopen/rollback and selected resource/growth comparisons | Full type-operation combinations, broader member indexes, references nested inside collection elements, primary keys wider than four fields and additional authoring policies |
| M2 — Fluent queries | Bounded predicates, projection, proven ordered paths, bounded complete sorting with per-field directions, live pages, canonical and first-occurrence DISTINCT, grouping, counts/extrema/sums/averages and retained exact aggregation | [Bounded query closeout](#m2-bounded-query-closeout). Larger or cross-message sorting needs a consumer requirement. M4 tracks production workload acceptance and per-entity Wasm cost. |
| M3 — Schema maintenance | Identified whole-database copy, validation, cutover, cancellation and retired cleanup; upgrade recovery, successive migrations and [byte-limited copy recovery](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#byte-limited-migration-recovery-0276-worktree) on maximum-size rows | Added entities start empty; source entities and keys must survive. Broader resource envelopes and long-term allocation policy. Supplier-specific slot reuse remains deferred |
| M4 — Product qualification | Completed the current mounted-host pass for mixed writes, upgrade, migration, retained counts under contention and [ordinary query calls](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#ordinary-query-calls-on-the-mounted-host). SQLite supplies the external query reference. The [qualification guide](../../qualification/README.md#sqlite-reference-and-ic-db-measurements) lists installed workloads and the indexed growth check. | Production workload acceptance remains open. The read-only fixture establishes handler instructions for the measured populations; individual query cycle charges are unavailable. Revisit when an application workload, an attributable charge, or a regression gives a concrete question. |
| M5 — Extensions | Active. Primary-key upsert is the first selected application journey. The [write contract](#6-writes-commit-and-recovery) covers lazy creation, replacement and retry. A [native batch test](../../crates/ic-db/tests/write_contracts.rs) covers changing a reference and replacing its target in one commit, refusal on a missing target, and reverse-reference enforcement after reopen. The [mounted upsert test](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#managed-upsert-across-an-installed-upgrade) covers a committed reply, same-Wasm upgrade, identical replay and atomic unique conflict. | Select further extensions against a concrete caller requirement and observable acceptance case. Open M1–M4 boundaries remain with their respective milestones. |

#### M2 bounded query closeout

The synchronous `has_at_least(n)` terminal shares count admission and access paths.
A maintained count or the nth match proves the threshold. Exhaustion proves a
shortfall, and an inconclusive work limit refuses. Zero succeeds after admission.
The result occupies one byte. Covered index ranges need no owner reads.

| Query combination | Supported result | Boundary callers can rely on |
| --- | --- | --- |
| Filter + ordered path + entity or projection | Live pages of entities, named records, one typed column or a tuple of 2–4 columns. A unique tie-breaker orders equal keys. | Sparse pages can be empty and still carry a continuation. Updating an ordering key or filter membership between calls can repeat or omit a row. |
| Projection + DISTINCT | A unique projection or contiguous equal keys can stream. Otherwise, one call can collect a complete bounded set. | Scattered duplicates require state. The synchronous collector admits up to 32 distinct tuples within its work, result and byte limits. Retained DISTINCT can page up to 255 completed tuples if the job fits its 16 KiB frame. |
| Ordering without a matching index, including sorted DISTINCT | Sorted `fetch()` requires every result to fit one page and returns `TooManyRows` on overflow. Use `top(n)` for the best 1–32 results. For non-unique projected tuples, sorted DISTINCT requires that the order lead with the varying projected fields after equality proofs. | No fallback sort cursor. An unsupported DISTINCT order refuses. Insufficient work or retained space refuses the whole result. An explicit index must supply the requested order. |
| Filter + scalar or grouped aggregate | Counts, extrema, sums, averages and supported summaries use qualifying input. Group predicates, aggregate ordering and output limits apply to completed groups. | A row limit cannot truncate aggregate input. Row-page cursors cannot serve as aggregate checkpoints. Grouped reductions admit up to 32 groups before group filtering. State and output must also fit the selected operation’s byte bounds. |
| Retained exact aggregate + writes + completed pages | Steps resume against the captured entity revision. Group filtering and ordering precede completed-output pagination. | A committed change to the source entity invalidates a running job, including a write outside its filter. Writes to other entities allow progress. Retrying is explicit. An already completed result remains independently pageable within its lifecycle. |

**Sort decision.** Keep the bounded complete sorter. The largest qualified open-ended workload sorts 512 candidates with a 512-candidate budget, up to four requested sort fields, a 4 KiB comparison key and 128 KiB of retained key/output buffers. Use an order-producing index for larger live listings. Reopen cross-message sorting when an actual query needs an order that an index cannot supply and the consumer can specify input consistency, page semantics and space. Frozen IcyDB’s `6d421e3` executor also separates order admission from bounded selection. Its larger-window machinery has no demonstrated need at a 32-result limit.

**Disposition.** Close feature work for this bounded M2 contract. The composition review and selected SQLite and installed Wasm probes identified no outstanding correctness blocker for these combinations. A wider type/operation combination needs its own admission rule and witness. For M4 adoption, two measured costs remain: 4,504 Wasm bytes per added entity from 8 to 32 in the eight-shape fixture, and 50.30M instructions for a grouped count selecting 415 of 511 rows (32.12M on legacy). Controlled write schedules establish job invalidation and completion behavior; acceptance under real application traffic remains workload-specific. [Closeout measurements](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#bounded-m2-closeout-on-pocketic-0276-worktree)

M4 rechecked both costs on 0.27.8. For the dense category, an owner-validated scalar count with identical predicates used 50.05M instructions and grouping used 50.12M. The eight-shape Wasm slope remained 4,504 bytes per entity from 8 to 32. Within one 64-alternative enum, distinct named scalar payloads added 4,090 bytes over sharing one type. Warm typed query work also increased, leading to the [paired typed-admission experiment](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#typed-admission-on-compiled-schema-v1). [Grouped cost controls](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#dense-grouped-count-on-0278) and [named-type growth](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#entity-and-named-type-growth-on-0278).

On 0.28.0, the 8-to-32-entity growth was 2,683 bytes per entity with direct operations, 3,482 with one fluent shape and 4,519 with eight. Further size work should distinguish repeated typed call sites from shared query execution. [Installed growth matrix](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#reachable-queries-per-entity-on-0280).

Three fetch-wrapper experiments on 0.28.1 left the eight-shape slope above the comparison ceiling. Keep the shared raw executor and the existing session read borrow through typed entity decoding. Revisit this boundary if a candidate preserves that lifetime and improves the measured size and read costs. [Matched PocketIC runs](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#fetch-wrapper-experiments-on-0281).

The [matched per-entity growth comparison](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#matched-per-entity-wasm-growth) exercises the same inserts, key lookups and indexed listings on both engines. From 8 to 32 entities, IC DB adds 40% fewer bytes per entity with eight fluent shapes. At 5,818 bytes per entity it fits the 8 KiB budget. Report direct operations and repeated fluent calls separately, and retain read-cost checks when changing either boundary.

For dense-category grouped reads, a declared equality-plus-range index reduced cost when the amount predicate excluded most owners. On 0.28.1 it also raised the full-category count and insert costs. The fluent query already benefits without a hint. Keep index choice workload-specific. [Matched reads and writes](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#grouped-count-with-a-compound-range-index).

#### Application qualification

The [installed host comparison](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#installed-multi-entity-host-footprint-0291-worktree) measures Wasm and install/upgrade cycles for the records fixture with and without the mounted workload. Sharing aggregate admission through the resolved entity descriptor reduced the combined delta from 127,641 to 125,237 bytes. In a separate matched pair, enabling the same retained counts on a second entity still adds 5,984 bytes. A production canister still needs its own size and cycle budget.

The [skewed application workload](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#skewed-application-workload-02310)
checks a 128-item listing and exact count on the same Canic mount. Moving an
item changes indexed membership and invalidates an in-progress count. A new
count finishes across upgrade. The fixture measures complete listings before
and after the first post-upgrade update, with budgets of 1, 8 and 32
candidates per page and a fixed two-row output limit. The qualification
application uses eight candidates by default and accepts an explicit budget
for sparse-page and larger-page comparisons. The [live continuation witness](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#live-listing-after-the-cursor-row-is-deleted) also resumes an empty page after its last examined row is deleted and other items enter or leave the filter. A second mounted case holds filter membership fixed and moves two items across a score-order boundary, demonstrating both a repeated ID and a missed ID.

The [mounted batch comparison](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#mounted-indexed-updates-by-batch-size) measures total cycles and peak handler work for the same twelve indexed changes committed in batches of one, four and twelve. Each run checks the resulting rows, index order and per-batch revision advancement.

The CLI demonstrates product schemas, bounded queries and aggregates against a
temporary local fixture. Version 0.18 adds `db migration-demo`
with a real local canister upgrade during copying. Canic owns the remote inspection client.

The 0.21 local console includes `BinaryObject` for synchronous queries,
maintained counts and retained aggregates. `--payload-min`/`--payload-max` accept `0x`-prefixed hex
pairs (0–1024 bytes); the CLI decodes these to byte operands before transport.
Projection, DISTINCT, ordering, payload grouping/counts and min/max reuse the
existing fluent endpoint. Hex output is presentation-only, with `0x` distinct
from absent `—`. The engine and stored fixture schema do not change for this
adapter addition. Retained counts, DISTINCT counts, min/max and payload groups
use existing job endpoints, progress and explicit cancellation. The
0.22 console also accepts payload bounds for retained aggregates, reconstructing
the same fluent predicates on start and resume. Existing job admission rejects
changed predicates without advancing progress; nonmatches consume scan work and
empty results still require completion. No engine or durable job format changes.
This retains the signature-mismatch refusal lesson from frozen IcyDB `6d421e3`,
`db/cursor/tests/mod.rs::prepare_grouped_cursor_rejects_signature_mismatch`;
the CLI uses IC DB's existing job binding, not a copied cursor framework.
The 0.22 console exposes optional Blob grouping and projected
DISTINCT counts: absence is one group/value, distinct from empty bytes, while
`count:optional` excludes absent values. This preserves frozen IcyDB `6d421e3`'s
`db/executor/aggregate/value_reducer/tests.rs::count_ignores_owned_and_borrowed_nulls`
lesson through existing IC DB operations, without copying its reducer machinery.
Native retained-Blob qualification now also merges duplicate byte keys across
sparse primary scans and indexed input, reopening both stores between advances
and completed pages. An independent Rust map checks exact counts and final group
selection; this complements, rather than extends, the recorded Wasm upgrade proof.
Optional-Blob retained checks also preserve absent versus empty keys and zero
present-field counts across chunks/reopens on primary and indexed paths.
Optional-Blob filter flags remain outside the console's selected surface.
The 0.22 fluent Blob prefix increment reuses the escaped component comparison
and secondary prefix range used by Text. Prefix matching begins at the component
boundary, so zero escaping preserves raw-byte prefix identity. Blob suffixes
also use the shared comparator, rejecting matches that begin inside a zero escape.
Blob substring matching is a bounded residual filter as described below.
Frozen IcyDB `6d421e3`, `db/predicate/runtime/mod.rs` and its
`borrowed_field_pairs_match_general_comparison_semantics` regression, retain strict
Text/Blob separation but do not implement Blob prefix comparison. IC DB extends
its existing mechanism, without copying IcyDB's coercion/value dispatch. Native
checks compare scans, index seeks, sparse/reverse pages and retained reopen with
raw byte-slice results. The local console exposes `--payload-prefix` on query and
retained aggregate commands, combining it with inclusive byte bounds through one
shared predicate builder. The private query/retained request tuples change with
their callers; durable row, index and job formats do not. Qualification evidence
and its exact Wasm identity are recorded in the qualification guide.
The fixture accepts `--payload-contains HEX` for bounded substring filtering on
synchronous and retained queries, including an empty needle (`0x`).
Version 0.22.1 also exposes `--payload-suffix` for both commands through that same
builder. Prefix, suffix and inclusive bounds compose; suffixes use the existing
residual predicate, and retained jobs bind them across resume. The private
transport is not an application protocol or backward-compatible service.
IcyDB `6d421e3`'s `sql_query_result_from_statement_keeps_blob_projection_typed_until_rendering`
regression supplies the binary-versus-display distinction; its SQL packaging and
dynamic result hierarchy are not copied.

The [schema inspection API](../guides/schema.md#inspect-a-compiled-store-schema) borrows
compiled entity descriptors and emits each reachable named definition once. Like frozen
IcyDB's `db/schema/describe` at `6d421e3`, IC DB reports admitted metadata. Here
the executable supplies the descriptors, including checked types. Maintained counts
come from a separate admitted database read.

The foreground CLI owns line editing. The prepared Testkit launcher owns the
server for the one-hour command lifetime and handles cleanup on exit.
See the [console guide](../guides/console.md) for commands and limits and the
[installed-console receipt](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#installed-console) for the measured fixture.
Frozen IcyDB `6d421e3` supplies the named-schema rendering lesson
(`shell/render/tests.rs`, `verbose_dossier_golden`) and Rustyline precedent
(`shell/interactive.rs`); its SQL statement loop and persistent dossier are not
copied. Host Text owns terminal escaping and table layout; Clap owns command
admission after Shlex splits words. No deployed representation changes here.

Canic owns application endpoints. The application supplies its schema, storage
initialization and per-caller authorization. The earlier three-handler adapter
was a qualification probe. Its [integration receipt](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#canic-typed-application-integration-019)
records the bounded batches, sparse live pages, upgrades and cancellation it exercised.

This preserves IcyDB's application-supplied, synchronous caller authorization
before request construction (`crates/icydb/src/guards/mod.rs`, frozen `6d421e3`).
It does not copy its generated SQL/schema surface, session executor or transport
into IC DB. Mounting follows Canic's existing Blob hooks; application policy
remains outside both engines. An operation-level authorization grant does not
replace any tenant/row checks required inside an application's typed handler.

### Application inspection

Canic owns the inspection protocol, verified client and installed endpoint tests. Applications decide which callers can inspect a catalogue, selected schema and maintained count. IC DB supplies the schema and admission facts and qualifies bounded fluent listing semantics. The local `db` console operates on the fixture. Its count, schema, aggregate and migration commands share typed request/reply framing over measured PocketIC calls. Command handlers interpret application errors and format results. Frozen IcyDB `6d421e3`, `icydb-cli/src/shell/call.rs`, also separates invocation from rendering. The local fixture uses bounded Postcard for its private methods. Canic adapters own the Wire protocol for mounted application endpoints.

The M1–M5 table above tracks open delivery boundaries. See the [runtime guide](../guides/runtime.md) for application behavior and [qualification commands](../../qualification/README.md) for current checks.

Qualification follows the mechanism that becomes real:

| Delivery gate | Evidence required before claiming that result |
| --- | --- |
| M1 persistent records | Macro diagnostics and codec bounds; absent/default/managed-value behavior; exact admission and incompatible reopen refusal; row/index/allocator/revision atomicity, including instruction exhaustion and relevant supplier failures; first matched Wasm and complete read-modify-write measurements |
| M2 fluent execution | Delivered type/operation combinations, full-sort and aggregate oracles, bounded continuation/finalization/cleanup, contention outcomes and entity/query-shape growth |
| M3 supported maintenance | Real codecs and dependency validation, complete repeated migrations, cancellation/reopen, capacity refusal and progress within supported per-message bounds |
| M4 adoption | Comparable costs across retained capabilities and host integration; explicit scope reductions and relocated responsibilities; SQLite checks for comparable query behavior |

These gates do not report missing product tests as passed M0 evidence. Nor do they
require implementing the full type/query/migration engine inside qualification.
M0 contract acceptance and implementation authority remain separate from these
later delivery gates.

## 10. Measurement and qualification

Aim for ordinary application queries to stay under 10 million instructions per call.
Track 10 million charged cycles per call as a separate cost target wherever the charge
can be measured. Exceeding either target should be rare on representative workloads
and warrants investigating the access path, rows visited and call overhead. These are
qualification targets; callers can still run more expensive bounded operations.
For retained aggregates, report peak instructions and attributable cycles per update
as well as the total cost to finish or invalidate the job. Label handler-only measurements
and report unavailable cycle charges explicitly.

The [0.22.3 application and growth measurements](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#application-workload-and-wasm-growth-on-storage-078)
qualify one three-entity lifecycle on Storage 0.78.0. In the controlled fluent
fixture, seven additional typed entities add 4,015 uncompressed Wasm bytes each
on average. Seven additional shapes on one entity add 1,309 bytes in total.
The 2 KB entity objective remains open. The same receipt separates index write
cost, repeated Canic endpoint wiring and newly reachable application operations.

The [IcyDB comparison matrix](https://github.com/dragginzgame/ic-db/blob/v0.42.5/qualification/README.md#comparison-with-frozen-icydb)
was the historical cross-product summary of recorded matched costs, structural differences
and gaps. The detailed receipts below and in qualification own their evidence.

The [matched first-page fluent probe](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#matched-fluent-first-pages-018)
checked six indexed/residual query cases on both typed APIs over 32 rows,
before and after upgrade. IC DB uses 64.8–73.7% fewer instructions for those
successful cases. Legacy public-lane scan/sort refusals and differing limit/cursor
contracts are recorded separately; no broad fluent parity or successful-sort
speedup follows. The probe reuses the scalar hosts/oracle without product changes.

The 0.19 [grouped comparison](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#matched-grouped-aggregates-019)
adds count/sum/min/max over required Nat64 categories to those same hosts. All 32
cases agree with independent results before/after upgrade and preserve backing.
Four-group queries use 74.0–76.0% fewer IC DB instructions. Legacy integer sums
return Decimal; exact adapter conversion is included. Zero-key field aggregates
were refused by the frozen public lane, so both final queries use explicit group
keys. No product mechanism or frozen code is copied or changed. Rich types,
averages, retained jobs, resource ceilings and contention remain unmatched.

The broader 0.19 [query matrix](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#broad-query-matrix-019)
now checks 195 cases across balanced/skewed 32/128/511-row populations before and
after upgrade: 4,680 checked executions, 1,908 successful matched pairs and 432
separately reported legacy sort refusals. The original small-fixture gains do not
generalize uniformly. Prefix counts cost up to 14.4× legacy instructions, and
selective grouped queries up to 2.6×, while full-input grouping and ordinary
listings remain cheaper in the selected cases. The count gap reflects scanned,
validated rows versus maintained prefix metadata. The grouped gap exposes IC DB's
default unordered primary scan versus legacy's chosen category index. Explicit
index selection is already available; changing default admission/access choice
needs its own semantic and mixed-selectivity evidence. This benchmark introduces
no counter, optimizer framework, codec or product behavior change. It retains
negative results and does not treat unsupported requests as performance wins.

The subsequent [access-path control](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#aggregate-access-path-control-019)
confirms that selecting an index unconditionally would regress dense grouping:
at 511 rows, explicit indexed grouping is about 7× cheaper for missing categories
but 4.1–4.2× more expensive for the whole input. Even a populated quarter of the
fixture is cheaper through the primary scan. Keep the current default and explicit
selection; do not introduce a supplier-specific crossover constant or infer a
new optimizer framework from the selective-case loss alone.

The [maintained-prefix candidate](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#maintained-prefix-count-candidate-019)
is isolated from the product engine. It tests exact stable first-component counters
with signed net batch deltas and explicit metadata lookup, retaining row-validating
counting. The selected 512-row count drops from 7.80M to 0.67M instructions, at
7.31% more insert instructions, 12.06% more for changing-category replacement and
7,955 extra raw Wasm bytes. It preserves IcyDB's synchronized/complete-count rules
without its journal-overlay/cache machinery, but stores one 25-byte logical
record per distinct eligible prefix and never evicts it. Adoption requires an
explicit counted-prefix/schema contract, wider qualification and a deliberate
bounded publication-validation policy; the current probe only validates counter
record shape and independently checks selected rebuilt results. No public API,
format change, automatic planner policy or runtime DDL is adopted by this probe.

The [exact-count scaling probe](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#exact-count-scaling-019)
records a counterexample to blanket performance claims. IC DB scans and legacy
reads maintained cardinality: by 128 rows legacy is cheaper for populated entity
and category counts in this fixture. At 512 rows, IC DB's whole-entity synchronous
count refuses its work bound while legacy completes; an explicit category prefix
with 129 matches costs 7.80M versus 1.50M instructions. Missing prefixes remain
cheaper in IC DB. Both engines preserve expected counts across upgrades. Retained
count is IC DB's existing larger-input option, with cost still unmeasured here.
Do not import legacy's cardinality-build/fold machinery on the strength of this
probe. Any selected counter addition must justify write/storage costs and preserve
atomic updates, format admission and maintenance; this original scan probe changed
no product mechanism. The preceding grouped receipt now explicitly
records IC DB's default primary scan versus legacy's selected index.

The [count decomposition](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#count-cost-decomposition-019)
separates opening from real query execution and fixed-fixture raw supplier
controls. With 512 rows/129 category matches, indexed work is 7.38M instructions;
raw index traversal is 1.08M and adding owner-row fetches raises it to 5.58M.
Opening added 0.46M. The 0.19 implementation fetched and validated each matching owner.
Today `count_validated()` requests that guarantee explicitly. Ordinary `count()`
can count a fully covered index range without fetching owners. The figures above
measure the earlier implementation.

The isolated [entity-count candidate](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#maintained-entity-count-candidate-019)
adds eight bytes to the existing revision record, with final batch deltas and no
extra metadata key/write or WAL. At 512 rows its metadata count costs 574,791
instructions versus legacy's 1,413,832; the host adds 1,159 Wasm bytes and sampled
read/modify/replace adds about 0.20% instructions. Native and Wasm probes cover
selected refusal, rollback, same-format copy and executable-reopen boundaries.
The maintainer subsequently authorized adoption as a format hard cut for 0.19.
It inherits legacy's fail-closed metadata lesson, not its online builder,
generation/folding or general statistics machinery. That release retained row validation for fluent counts. No old-format converter is required for this
cut; earlier formats refuse intact. The adopted physical format versions all
live/frozen/copy records instead of changing the schema fingerprint. Prefix
counts require their own bounded storage/write-fan-out decision;
the addition does not resolve that measured gap. The
[adopted receipt](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#maintained-count-adoption-019)
records the final +967 Wasm bytes and about 0.11% sampled write-journey overhead,
plus product fault and maintenance checks; candidate figures above remain historical.

The figures below are an evidence history, tied to their recorded source,
supplier graph and reachable workload. Successive runs do not form a benchmark
of the entire current engine. Preserve those identities and limitations; current
delivery status belongs in section 9. The
[2026-11-16 scalar refresh](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#scalar-comparison-refresh-018)
reruns the existing matched workload against current IC DB and frozen IcyDB;
earlier receipts below remain historical rather than being silently replaced.

For performance changes, capture the same IC DB workload before and after the change. Record source revision, working changes, lockfiles, compiler, features, target, build profile and supplier graph. For comparable query semantics, run the SQLite reference suite. Use the installed IC DB fixture for Wasm, instruction, cycle and stable-memory measurements.

Historical comparisons used frozen IcyDB revision `6d421e3601a3d71e42af23ea5fe6b168cb6ef2ac` (verified 2026-11-14).
The retained [Wasm footprint report](https://github.com/dragginzgame/icydb/blob/6d421e3601a3d71e42af23ea5fe6b168cb6ef2ac/docs/reports/recurring/wasm-footprint.md)
describes an older SQL-enabled build, omits code-section bytes and explicitly
distinguishes planner-free typed lookup from dynamic planning. The historical
[performance matrix](https://github.com/dragginzgame/icydb/blob/6d421e3601a3d71e42af23ea5fe6b168cb6ef2ac/docs/reports/recurring/perf-matrix.md)
also uses an older revision and PocketIC version. Reuse their workload and
attribution lessons; neither is a numerical baseline for this candidate. The first
SQL-disabled IcyDB-only baseline is recorded below, followed by the recorded
matched scalar comparison. Broader fluent/runtime parity remains unmeasured.

Baseline admission checked after the 0.1.1 release (2026-11-14): the frozen product
workspace resolves offline with its existing lockfile. Selecting only `icydb`
with `--no-default-features --target wasm32-unknown-unknown` reports facade
features `[]` and core features `[default]`, without SQL. Whole-workspace metadata
instead unifies SQL from other members, so it is not evidence of the selected
measurement graph. The frozen database package version is 0.310.2; the recorded
Git revision, not a later design directory's version, identifies the baseline.

The historical typed audit actors belong to the separately deferred
`testing/canic-adapter` workspace. Its locked offline resolution refused in that review:
Runtime guard 0.17.1 (via Storage 0.64.0 in the logical-memory fixture) conflicts
with `ic-cdk-executor` 2.0.0 (via Platform 0.8.3 in the older actor graph).
IcyDB's own instructions already classify that adapter workspace as deferred.
Do not alter the frozen source or use this refusal as evidence that the product
engine cannot build. The subsequent baseline used the resolving SQL-disabled
product graph with a minimal host; Canic composition remains separate qualification.
These are dependency-admission findings, not compiled Wasm, instruction/cycle
measurements or a reason to lower the comparison's behavioral requirements.

The retired `make m0-icydb-baseline` probe built that immutable Git revision
through the qualification workspace, independently of local IcyDB files. It uses
the then-reviewed supplier selection (Storage 0.74.0, Runtime 0.22.2,
Types 0.20.2 and Wire 0.22.1), not the original IcyDB lockfile. Target facade
features are empty, core features are `default`, and only the native schema
generator adds `build`; SQL is disabled. One synthetic journaled entity has three
Nat64 fields (`id`, `category`, `amount`) and one `(category, id)` index.
Thirty-two independent inserts, duplicate refusal, hit/miss reads, an ordered
category listing, an index-changing read/modify/replace and unchanged-upgrade
reopen pass against independently constructed expected tuples.

Measured on 2026-11-14 with Rust 1.100.0/LLVM 23.1.5, the qualification `release`
profile (`z`, fat LTO, one codegen unit, abort, stripped symbols), no post-link
optimizer, and Testkit 0.104.0/PocketIC 16.1.0 application subnet:

| Baseline observation | Result |
| --- | --- |
| Complete uncompressed Wasm | 3,085,116 bytes |
| Code-section payload, Host Artifacts inspection | 2,976,507 bytes |
| Primary-key hit / miss | 1,098,700 / 1,072,863 instructions |
| Category listing, eight matching rows | 3,083,202 instructions |
| Read/modify/replace call | 2,932,585 instructions; 10,027,045 cycles |
| Subsequent settling call | 4,089,425 instructions; 11,169,285 cycles |
| All rows/index results after unchanged upgrade | Pass; two explicit startup advances |

The artifact SHA-256 is
`fb3899e4f2e910620b6eabd17ecb50a7aea97c17b34210f9790e861883805c99`.
The [benchmark instructions](https://github.com/dragginzgame/ic-db/blob/v0.42.5/qualification/README.md#frozen-icydb-baseline)
define the workload, measurement boundaries and reproduction command. Raw build,
feature/compiler records and local runs live in the ignored qualification evidence
directory. The M1 lockfile subsequently advances Storage to 0.74.1, Runtime to
0.22.3 and Types to 0.20.3; rerunning now measures that newer graph. Preserve this
older artifact/version record; the matched comparison below records its refreshed graph.
Successful journaled writes request follow-up work: the driver explicitly settles
after each write and reports it separately. Include both parts in a complete-journey
comparison; the measured replacement totals 7,022,010 instructions and 21,196,330
cycles under this settling policy. It does not measure Canic's actual scheduling
policy or sustained-write throughput. Counter intervals include database session
and request accounting/result mapping but exclude Wire encoding; cycle deltas
include host/system costs. No query-cycle estimate is inferred.

This establishes one baseline, not general budgets, product parity or savings.
It uses IcyDB as a dependency, without copying engine source into IC DB. The two
fixture packages accommodate its native schema/actor generator; they do not set
the new product's crate structure. Keep its genuine journal/startup costs in the
comparison while excluding SQL and the old audit host. No IC DB runtime capability
or attribute was removed by this measurement. The following matched comparison
runs those values and operations through IC DB. This IcyDB-only baseline does
not measure broader schema, entity/query growth, aggregate or host workloads.

## 11. Hard cuts, adoption and open decisions

New persisted formats and public APIs are permitted design candidates. They do
not authorize rewriting or deleting an existing IcyDB installation. No automatic
import, fallback decoder or in-place format conversion is planned. Any eventual
migration needs a separate consumer-approved export/import or retirement plan,
with integrity checks and a recovery/disposition owner. Within a supported IC DB
contract, interruption recovery and promised upgrade preservation remain required.

Section 9 owns current delivery status, gaps and qualification gates. Do not
settle them accidentally through implementation. A required ordinary mutation
that exceeds the synchronous batch contract needs explicit maintenance or a
separately accepted scope change. Live cursors do not establish exact aggregate
input, and accepted migration downtime does not authorize query write freezes.
Any proposed capability cut needs a concrete reason, not lack of application use.
At adoption, assess measured benefit after consumer changes, missing capabilities
and supplier responsibilities are included.

Canic owns remote inspection, target selection and credentials through
`canic db inspect`. IC DB qualifies its database behavior behind the mounted
application handlers. The [mixed-history fixture](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#mixed-history-qualification-019)
exercises authorization, queries, writes and upgrade recovery on PocketIC.

The accepted broad query/type scope remains intact. Nested references/indexes,
composite primary keys and broader maintenance envelopes remain tracked in section 9. The M2 closeout records the decision on larger sorting.
Keep the current synchronous write and explicit-maintenance contracts while
qualifying real application combinations; do not reopen prefix-counter tuning
merely because the integration work has a different owner.

A negative answer can stop the rewrite or change its scope. The goal is a simpler
useful database, not completing a rewrite because a repository now exists.

## 12. Source record and confidence

The design review sharpened M0 requirements; it did not independently verify the
repository observations below. The subsequent M0 experiment is recorded separately
from those observations. Neither the review nor that probe establishes full
consumer adoption, supplier qualification or a performance improvement.

Read-only investigation on 2026-11-13:

- IcyDB at HEAD `c71f242833b2c490aaf11f68a62cb72c1b48e340`, with substantial
  uncommitted 0.311/tooling/dependency work. Inspected current README, schema
  authoring guide, persisted-format inventory, `db`/`db::schema` ownership,
  mega-audit findings/programme/schema-lifecycle-removal and 0.311 status.
  The type-operation review also reads `crates/icydb-core/src/value/mod.rs` and
  `docs/contracts/QUERY_PRACTICE.md` without changing the frozen checkout.
  These observations included uncommitted work before the subsequent maintainer
  freeze. The freeze does not by itself capture a reproducible benchmark baseline;
  revision plus working-tree identity still need recording for comparisons.
- Later schema closeout inspection found IcyDB at clean HEAD
  `6d421e3601a3d71e42af23ea5fe6b168cb6ef2ac` (the freeze commit). Read its current
  schema-authoring guide, entity declaration fixtures, entity-rename and schema-guard
  integration tests, and scoped change history. These add caller-authored ID,
  omitted-versus-null, explicit identity and host authorization requirements;
  they were not executed here. This later revision supersedes the earlier dirty
  checkout as a source for new research, not as a measured benchmark result.
  The M1 authoring proposal rechecked `docs/guides/schema-authoring.md` at this
  same clean revision: empty-body entity attributes, typed keys and field access
  carry forward as ergonomics; separate emission modes and generated write-input
  families are not automatically retained. No IcyDB implementation was copied.
  Optional-unique/write-policy review additionally read
  `crates/icydb-core/src/db/schema/snapshot/tests.rs` and
  `docs/contracts/WRITE_ADMISSION.md` at that revision: retain explicit nullable
  membership, omission/null separation and managed-value ownership; express
  them through compiled/fluent contracts instead of importing SQL predicate
  parsing, runtime schema activation or the journal/marker lifecycle. IcyDB tests
  were inspected, not rerun. The local optional-unique probe is independently written.
  The optional-aggregate review also inspected
  `crates/icydb-core/src/db/executor/aggregate/value_reducer/tests.rs` and its
  reducer at the same frozen revision. Retain absent-operand exclusion and empty
  aggregate results; do not automatically copy the shared value reducer or its
  decimal conversion/result representation. The native exact-total witness is
  independently written and does not establish numeric parity with IcyDB.
- Canic at HEAD `8ef9529ed65984817c74621c4a9a6b56806cc14c`, with active uncommitted
  rewrite work. Its system design and M0 first-journey record motivated the
  user-journey/disposition/experiment approach. Canic was changing during the
  investigation; no statement here certifies its current implementation stage.
- Earlier local Toko inspection is superseded: the maintainer identified the
  checkout as obsolete and deleted it. Its schema proposal and consumer-specific
  milestone gates have been removed. GitHub metadata confirms the authorized
  tier-2 source is private `dragginzgame/toko`, default branch `development`.
  The [ordered listing probe](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#ordered-listing-beyond-one-calls-scan-budget)
  records a subsequent pinned review of one marketplace ordering. Future
  compatibility findings must record the inspected revision; repository access
  alone does not validate the withdrawn local observations.

The earlier IcyDB audits already show important convergence in mutation,
traversal and candidate construction. They do not establish multiple wholly
redundant engines or a defensible whole-subsystem deletion count. This design
therefore challenges the required breadth and representation/state ownership;
it does not promise savings from renaming crates or repeating completed cleanups.

Use the [product lockfile](../../Cargo.lock), [qualification lockfile](../../qualification/Cargo.lock)
and [tooling receipt](../../.toko-tooling.snapshot) for current selections.
Earlier supplier measurements retain the versions and workloads used in those runs.
The [Platform adoption receipt](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#platform-adoption-019)
covers identity persistence and rollback across the tested upgrade. The
[simulator ownership receipt](https://github.com/dragginzgame/ic-db/blob/8b8ab8efab02c79f2725ba23ee970df82caedc0c/qualification/measurements.md#external-simulator-ownership-019)
covers explicit server selection, CLI startup and attempted instance deletion.
Use the [qualification guide](../../qualification/README.md) for setup today.

### Historical M0 mechanism evidence (2026-11-14)

The Wasm probes below passed in local PocketIC with the published supplier versions
recorded by their runs, Rust 1.100.0 and the qualification Wasm release profile. `m0-contracts`
instead runs native semantic checks without PocketIC. Full
contracts, limits and run instructions live with the [executable probes](../../qualification/README.md).
These are synthetic mechanism witnesses, not product qualification or comparative
performance results. Limits in this table apply to these probes. Later product
checks separately cover instruction exhaustion, supplier failure, full generated
codecs and repeated migration; see sections 4 and 9. The current CLI uses the
product engine, replacing the original M0 console.

| Probe | Evidence established | Important limit |
| --- | --- | --- |
| Original M0 semantic probes | Numeric key/comparison agreement, canonical schema sensitivity and projection/DISTINCT/grouping composition; optional aggregate counts, empty results and exact bounded totals; work budgets preserve complete answers | Native candidates only; no product builder/codec/hash, full type coverage, general arithmetic/rounding or Wasm cost proof |
| Original M0 schema and row candidates | Named-field/variant and ordered-primary-key contract sensitivity, independent SHA-256 vector; bounded Wire framing plus recursive rows, strict map/set entries, canonical enum tags and field/value limits | Fixed native layouts; no complete graph encoder, generated storage traversal, row checksum guarantee or Wasm budget |
| `make m0-rollback` | Traps after allocation, row/index writes and surrounding application work restore the complete backing image; normal error returns retain previous writes; same-code reopen works | This probe does not qualify supplier-internal failures, instruction exhaustion or cross-message callbacks; later endpoint/product probes cover selected cases |
| `make m0-batch` | Final-state unique exchanges/release-acquire, present-only optional uniqueness, reference existence and indexed restricted deletion pass; refusals precede mutation; five index/row failure boundaries restore backing | Eight commands with numeric stand-ins; no generic/composite/nested constraint generation, rich codecs or corruption repair |
| `make m0-aggregation` | Twelve rows produce exact grouped sums in four advances; replay, progress rollback, cancellation and same-code upgrade pass | One fixed three-group sum; every one of five synthetically contended attempts invalidated |
| `make m0-maintenance` | Identified copy/index rebuilding, changed-transformation refusal, frozen-source enforcement, cutover, cancellation, identity refusal and upgrade-hook rollback; retired-slot reset/refill with growth, rollback and reopen | Six rows and predeclared allocations; reuse candidate is never published; no complete second cutover or production capacity proof |
| `make m0-reads` | Path/order refusal, sparse-page progress, actual reply-byte retry/refusal, ordered DISTINCT, cursor binding and live mutation cases pass | Eight rows and two direct paths; no full sort, filtered/unordered DISTINCT or broad type/predicate execution |

Raw backing comparisons cover allocator controls as well as logical rows.
Complete expected row/index sets and full-sort/projection oracles provide checks
independent of admission and traversal. The original rollback fixture grows from
42 physical pages (2,752,512 bytes) to 50 (3,276,800 bytes); traps restore its
42-page image. These numbers describe the fixture, not efficiency budgets.

Batch preparation retains only bounded intended changes in memory. Unique-value
swaps remove touched old index entries before installing new ones. Reverse
reference checks account for same-batch deletes/repoints; an unrelated user delete
examines zero candidates despite nine mappings elsewhere. Mapping existence does
not imply a mandatory mapping for every user. Multiple absent unique values,
absence/presence transitions and same-batch ownership transfer preserve complete
row/index contents; absent unique values still participate in reverse-reference
checks and survive reopen. No durable staging or ordinary-write journal was added.

Aggregation returns ordered sums `(0,300), (2,260), (1,220)` only after completion.
Value restoration still invalidates the captured revision; intermediate-state
writes do not. Completed output retains its captured revision after later writes.
The contention schedule demonstrates possible starvation, not its frequency under
representative write-rate distributions. The maintainer subsequently accepted
revision invalidation, server-retained expiring jobs and no completion guarantee
under continuous writes. Section 5 specifies the delivered product lifecycle
and quotas; this original probe did not qualify them.

Maintenance B-prime has the same target schema as B but a different transformation
identity and refuses B's partial output. Distinct source values colliding under
the target rule in separate chunks refuse without publication. Cancellation
preserves source data, but source-compatible A must restore ordinary service.
Source A cannot serve after target publication. Logical cleanup leaves physical
allocation at 50 pages.

Published IC Storage 0.74.0 `ALLOCATION.md` states that buckets are never reclaimed
or reassigned to another allocation. Its `src/adapter/map.rs` exposes explicit
collection reset within the same allocation; these are distinct guarantees.
The additional capacity witness resets only the fully cleaned original source
slot, copies six live target rows into larger candidate records in two-row chunks,
and repeats at equal and smaller sizes. For row widths 8/96/96/8 KiB, physical
pages were 50/58/58/58 and slot logical pages were 2/13/13/13 (64 KiB per page).
These are fixture capacity measurements, not production budgets or performance
comparisons. The candidate is never published. Full
candidate bytes and the live index are checked independently, live queries stay
intact, and reset/row/progress traps restore complete backing. Reopen resumes a
partial copy. This supports same-slot reuse, not transfer of freed capacity to
a fresh allocation or a completed repeated-migration protocol. Select the role
and compatibility contract or an explicit lifetime growth limit before product
adoption; do not hide the supplier constraint behind a database-owned allocator.

The read probe returns `[None, 10, 20, 30, 40]` across one-candidate DISTINCT
pages, with zero row fetches and no durable query state. It sizes tentative
success replies by re-encoding small pages; this is a bounded fixture technique,
not a selected production optimization. Cursors are revalidated logical seek
positions, not trusted receipts or authorization claims. Live updates reproduce
the accepted duplicate/omission behavior and cannot establish exact aggregate
input. Queries leave stable backing unchanged.

The numeric witness compares 91 decimal values across 8,281 pairs and agrees on
73 groups, including scale-equivalent values. Its 41-byte key demonstrates exact
semantics, not an efficient selected index format. The schema witness checks 19
identity-affecting changes; declared version discipline remains necessary.

The rollback, batch and read controls use different toy layouts on separate
fresh installations. Probe handlers are not a supported product format or public
API. The accepted M0 entry review permitted the subsequent product implementation.
Production resource evidence, remaining operation-specific contracts and matched
comparisons remain attached to the implementation gates rather than implied by
the small M0 probes.
