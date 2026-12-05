# IC DB changelog

## [0.53.7] - 2026-12-05

### 🔄 Changed

- Schema builds resolve primary-key fields once and group declarations by their owning store. Set elements and map keys use the runtime’s ordered-key support check.
- Indexed writes use the same direct and nested field lookup as queries.
- Browse pages resolve primary-key fields once per page. Schema inspection and typed admission share named-type validation, and records and enums use the common value-codec generator.
- Named projections match fields in a single pass. Merged OR scans reuse encoded filter values, and completed aggregate pages decode directly into their result vector.

### 🛠️ Tooling

- Qualification now uses ic-blob-storage and ic-blob-storage-wire 0.118.6. Canic and canic-macros 0.304.2 remain scheduled for the next mounted-host qualification refresh. The next host-tool refresh will evaluate ic-build 0.87.8 and the ic-testkit 0.111.1 launcher.

## [0.53.6] - 2026-12-05

### 🔄 Changed

- Exact browse lookups build keys in schema order without allocating a full row of operands. In-memory sorts resolve optional-field encoding once per sort field. Direct and nested literal filters share operand validation and encoding.
- Query planning carries the selected index and its seek prefix through execution and plan inspection. Sorted and DISTINCT scans share the validated row representation.
- Cursor validation and DISTINCT paging share secondary-key decoding. Composite-key order matching skips an intermediate list of requested fields.
- Range and merged scans use the same key/value representation. Retained DISTINCT pages borrow the selected keys for decoding.
- Retained DISTINCT jobs track first-seen positions as group state and preserve the existing checkpoint encoding.
- Schema field declarations validate options by primitive type. The fixture CLI shares filter and order arguments and selector help across `query` and `aggregate`.
- Bulk primary-key reads sort and group input positions for one storage lookup per distinct key. Results retain their original positions, including duplicates and misses.

### 🛠️ Tooling

- The qualification lockfile selects ic-blob-storage and ic-blob-storage-wire 0.118.5. The next mounted-host qualification refresh will evaluate Canic and canic-macros 0.304.2 against the current 0.303.0 fixture.
- Release preparation uses the qualified ic-build 0.84.1 metadata editor and ic-testkit 0.111.0 launcher. The next host-tool refresh will evaluate ic-build 0.87.8 and the ic-testkit 0.111.1 launcher. The Testkit library already resolves to 0.111.1.

## [0.53.5] - 2026-12-05

### 🛠️ Tooling

- Adopt Toko Tooling 0.48.4 to restore release metadata and retry preparation under macOS Bash 3.2. The history scan now recognizes two historical occurrences of the test allocation name `fixture.records.v1`.

## [0.53.4] - 2026-12-05

### ✨ Added

- `Batch::remaining_mutations()` and `StoreBatch::remaining_mutations()` report how many row mutations can still be staged. Encoded payloads must also fit the batch’s 128 KiB byte budget.

### 📚 Documentation

- Clarify standalone and mounted batch commits, strong and weak list references, and CLI fixture setup.

### 🛠️ Tooling

- Both workspaces use Toko Tooling 0.48.3 and its matching engineering baseline.

## [0.53.3] - 2026-12-04

### 🔄 Changed

- Secondary-index reads validate the fetched row without collecting its reverse list-reference entries. Writes and schema-copy validation continue to check those entries.
- Paged counts bind their cursor after the planner selects the index. Ordinary reads, count pages and retained jobs now declare how they stop at a work limit.
- The CLI and fixture use Strum 0.28.0 to derive aggregate names and migration action tags from their shared declarations.

Standalone Wasm consumers of IC DB and the CLI fixture codec can resolve thiserror 2.0.21. Both repository lockfiles include PocketIC 16.1.0, which requires exactly 2.0.18 for the fixture hosts. Revisit the locked version when PocketIC relaxes that requirement.

Release preparation uses the tested ic-build 0.84.1 metadata editor and ic-testkit 0.111.0 server launcher. The next host-tool maintenance pass will review ic-build 0.87.8 and ic-testkit 0.111.1.

## [0.53.2] - 2026-12-04

### 🔄 Changed

- The CLI and fixture share method identifiers and one definition of each aggregate supported in both immediate and retained queries.
- `db status` labels stable-memory pages correctly, and `db schema --help` distinguishes strong and weak references.

### 🧪 Testing

- Qualification builds share Wasm artifact selection and preserve the existing Cargo build logs.
- The nested-path benchmark uses `top(8)` for its ranked query. [Matched field-reader and planner measurements](../../qualification/measurements.md#shared-stored-field-reader)

### 🛠️ Tooling

- Both workspaces use Toko Tooling 0.48.0. The source-count launcher is now `tcloc`.
- Private integration qualification uses Canic 0.303.0 for the mixed-lifecycle host and driver. The release metadata editor and standalone PocketIC launcher retain their tested versions for this release. Their updates are deferred to the next host-tool maintenance pass.

## [0.53.1] - 2026-12-04

### 🔄 Changed

- Bounded count pages reuse the planner’s decision about when index keys can answer the query. Retained group paging and DISTINCT checkpoint validation keep their existing formats.
- The CLI library exposes its bounded hexadecimal decoder for fixture clients. Metrics initialization takes ownership of the supplied recorder on first attachment and preserves its counters on reattachment.

### 🎯 Qualification

- Both workspaces now use Toko Tooling 0.47.6 and its reviewed baseline for issue assignment and documentation upkeep.
- The release locks select IC Storage 0.80.10 and Canic 0.302.1 for the applicable workloads. The next dependency-maintenance pass will review Canic 0.303.0, the IC Build metadata tool (0.84.1 to 0.87.8), and the separately installed Testkit server launcher (0.111.0 to 0.111.1).

## [0.53.0] - 2026-12-03

### ⚠️ Breaking

- Sorted `fetch()` reports `TooManyRows` when matches exceed a nonresumable page. Use `top(n)` for ranked winners or an indexed order for cursor listings. The local console accepts `db query --top N`.
- Choose named row projections with `select_as::<R>()` before the terminal and reverse the entire ordering with `reverse_order()`.
- Retained jobs now select their operation before `start` or `resume`, for example `.retained().group_sum::<K, R>().start(…)`. Use `.page(size, after).resume(…)` for both grouped and DISTINCT results. Move DISTINCT response sizes from `limit` to `page`.

## [0.52.9] - 2026-12-03

### 🔄 Changed

- Fluent queries can return pages of primary keys with `keys()` and live partial counts with `count_page()`. Covered scans skip owner-row reads.
- Single-column projections support `min()` and `max()`. Eligible scalar extrema use an ordered index endpoint.

## [0.52.8] - 2026-12-03

### 🔄 Changed

- `delete_page` accepts equality on the leading primary-key field, including composite keys, with the same bounded staging and exhaustion check as secondary-index deletes.

### 🎯 Qualification

- The private qualification workspace now uses Canic 0.302.0.

## [0.52.7] - 2026-12-03

### 🔄 Changed

- A store now admits up to 256 entities. Existing stores and schema-copy checkpoints use the same encoding.

### ⚡ Performance

- Canisters that use the same fluent queries across many entity types share more of the code for reading a page and applying its row limit.
- Batch writes prepare the encoded row and its index keys together, allowing entities with matching layouts to share more generated write code. The indexed growth benchmark also exercises stores with 128 and 256 entities.

## [0.52.6] - 2026-12-03

### 🔄 Changed

- Schema validation, indexed writes and restricted deletes share the rules for which indexes cover every row. Grouped queries share result finalization, and bounded sorting and DISTINCT use the same memory accounting.
- The private qualification workspace now uses Canic 0.300.0.

## [0.52.5] - 2026-12-03

### 🔄 Changed

- Query execution and explanations share the same index-coverage decision. Schema macros resolve each secondary index’s metadata and row encoder together.

### 🐛 Fixed

- The CLI schema heading now lists the primary-key fields without describing generated keys as application-supplied.

### 🛠️ Tooling

- Both workspaces use Toko Tooling 0.47.4, including tracked Markdown counts through `toko-cloc --docs .`.

## [0.52.4] - 2026-12-03

### 📚 Documentation

- The README walks through a runnable schema and indexed lookup. Dedicated guides cover schema authoring, runtime usage, the CLI, and qualification commands. [#60](https://github.com/dragginzgame/ic-db/issues/60)

## [0.52.3] - 2026-12-02

### 🔄 Changed

- Query execution shares plan validation and field projection logic across read paths. The durable row format and schema fingerprint are unchanged.
- The private qualification workspace now tests the database adapter with Canic 0.298.2.

## [0.52.2] - 2026-12-02

### ✨ Added

- Entities can declare `timestamps(created_at)` or `timestamps(updated_at)` to generate a single managed field. Bare `timestamps` preserves the existing two-field schema and storage behavior. [#59](https://github.com/dragginzgame/ic-db/issues/59)

## [0.52.1] - 2026-12-02

### ✨ Added

- Row and field size limits accept quoted units such as `max_row_bytes = "64 KiB"` and `max_bytes = "30 KB"`. Equivalent integer byte counts produce the same schema fingerprint.

## [0.52.0] - 2026-12-02

### 🔄 Changed

- The default encoded row limit is 16 KiB. Entities can declare up to 128 KiB. To reopen backing created with the former default, explicitly declare `max_row_bytes = 4096` on those entities or migrate to the wider schema. A single large row can use a retained aggregate advance. Atomic batches still admit 128 KiB of encoded writes.

## [0.51.3] - 2026-12-02

### 🔄 Changed

- IC DB exposes the raw storage oracle through its test-support feature. The CLI shares schema inspection and relation types with Explorer. Database and qualification tests use ordinary Rust modules. [#58](https://github.com/dragginzgame/ic-db/issues/58)

## [0.51.2] - 2026-12-02

### ✨ Added

- Compound primary keys accept required unit enums and Timestamp fields. A range on the component after a fixed prefix seeks directly in either direction. [#56](https://github.com/dragginzgame/ic-db/issues/56).

## [0.51.1] - 2026-12-02

### ✨ Added

- Primary keys and compound references now support up to four fields, matching secondary indexes. Queries seek on consecutive leading primary-key equalities. Existing scalar and two-field primary keys keep their storage identity.
- Mounted callers can read an entity’s committed revision with `CanisterSession::revision::<E>()` to check whether a resumable scan needs revalidation. [#55 — Expose per-entity revision reads on CanisterSession](https://github.com/dragginzgame/ic-db/issues/55).

## [0.51.0] - 2026-12-02

### 🔄 Changed

- Complete bounded queries return `Error::TooManyRows` when an extra result is proven. Work or total output exhaustion still returns `Error::Limit`. [#54 — Distinguish proven row overflow from incomplete reads](https://github.com/dragginzgame/ic-db/issues/54).
- Standalone Subaccount fields and the subaccount inside Account share a compact encoding in rows and keys. Zero uses one byte and nonzero values use 33. Optional standalone fields preserve the distinction between absent and present zero. Stores using the previous encoding of either type refuse to open under the new schema.
- Both workspaces use Toko Tooling 0.47.3. Publication verification targets now receive the selected packages’ evidence directory, attempt directory and publication mode.

## [0.50.4] - 2026-12-01

### 🔄 Changed

- The optional logging and metrics features now use IC Logging 0.26.3 and IC Metrics 0.30.26. Qualification uses IC Wire 0.34.4 through Canic, and both workspaces use Toko Tooling 0.47.1.
- Browse pages retain their visible field positions in one bitmask. Index selection, DISTINCT and grouped counts share the same rules for determining which fields have a fixed value.

### 🧪 Testing

- Maintenance, query and primary-page qualification now install current Wasm fixtures for reopen and rollback checks. [ic-db#52 — Retire optional predecessor Wasm inputs](https://github.com/dragginzgame/ic-db/issues/52).
- Storage-format tests corrupt representative current headers and verify refusal preserves backing bytes. [ic-db#53 — Trim retired header inventories](https://github.com/dragginzgame/ic-db/issues/53).

## [0.50.3] - 2026-12-01

### ✨ Added

- Read a native page by store and entity name using a host-supplied field allowlist. Pages expose typed values, mark fields that exceed the byte budget and resume through the ordinary query cursor. Exact lookup accepts scalar and composite primary keys. [#51 — browse entity pages](https://github.com/dragginzgame/ic-db/issues/51).

### 🔄 Changed

- Bounded row reads share their limit and cursor checks across entity and projected results. Write preparation checks required targets and surviving dependents separately.

### 🧪 Testing

- The installed mixed-lifecycle fixture uses its own guarded read and write endpoints. Canic 0.293.0 supplies the optional status query for its source store. [Canic #161 — retire the bundled DB query/write mount](https://github.com/dragginzgame/canic/issues/161).

## [0.50.2] - 2026-12-01

### ✨ Added

- Stage a caller-sized page of up to 512 deletes by indexed field and value. The result reports the staged count and whether the range is exhausted, so callers can include final parent writes in the same commit. [#50 Stage one indexed page of deletes in a caller-owned batch](https://github.com/dragginzgame/ic-db/issues/50).

## [0.50.1] - 2026-12-01

### ✨ Added

- Collect complete query results with `collect_bounded` for entities and typed selections, or `collect_bounded_as` for a named projection. Callers specify the maximum matching rows and can set a whole-query work budget.
- Row queries explicitly ordered by a fixed-width primary key can merge ordinary secondary equality ranges for `filter_any` and `filter_in`. Query explanations report the participating indexes.

### 🔄 Changed

- Positional `get_many` accepts up to 128 keys per call, including repeated keys and missing rows.

## [0.50.0] - 2026-12-01

### ✨ Added

- Field references can declare `weak` for historical IDs in the same store or another store on the same canister. Strong references remain store-local. [#49 Support Explorer navigation for historical IDs](https://github.com/dragginzgame/ic-db/issues/49).

## [0.49.0] - 2026-11-30

### 🔄 Changed

- Schema inspection returns separate target entity and primary-key field names. The local fixture frame version advances with the positional response format.

## [0.48.0] - 2026-11-30

### ✨ Added

- Entities accept an optional explicit `namespace`. Typed references and inspection use the full store-local name. Dots in authored entity names must move to the namespace declaration.

## [0.47.1] - 2026-11-30

### ✨ Added

- Atomic batches admit up to 512 row mutations within the existing 128 KiB encoded new-row budget. Applications can read the limit from `Batch::MAX_MUTATIONS`.

### 🔄 Changed

- Adopt IC Platform Runtime 0.23.30 and Types 0.21.6. Qualification uses Canic 0.292.0.

### 🎯 Qualification

- On PocketIC, a 512-row batch with eight indexes per row completed insertion, replacement and deletion. The installed fixture verifies rollback, retry, upgrade and refusal at 513 mutations.

## [0.47.0] - 2026-11-30

### 🔄 Changed

- Strong references on a scalar primary key or the leading component of a composite primary key use the row key for restricted deletion. Omit the explicit reverse index selector on those fields. Handwritten `ReferenceSchema.index` descriptors use `None` for the primary key and `Some(handle)` for an indexed lookup.
- Stores whose previous schema selected a secondary index for these references have a new schema fingerprint. Export affected data with the previous release and import into fresh storage before cutover.

## [0.46.0] - 2026-11-30

### ✨ Added

- Declare two required fields as a typed primary key, page their ordered values and enforce compound references through a reverse index. [#47](https://github.com/dragginzgame/ic-db/issues/47)
- Enforce a scalar reference inside a directly embedded record with `references(member = "parent", entity = "Parent")` and a complete member index. [#46](https://github.com/dragginzgame/ic-db/issues/46)
- Declare a nonunique index with `filter(pending = true)` to index matching rows. Handwritten `IndexSchema` descriptors specify `filter: None` for complete indexes. [#45](https://github.com/dragginzgame/ic-db/issues/45)
- Inspect a fluent fetch plan before executing it with the optional `explain` feature. [#44](https://github.com/dragginzgame/ic-db/issues/44)

## [0.45.0] - 2026-11-30

### ✨ Added

- Generate entity-local `Nat32` and `Nat64` primary keys with `pk(field = "id", auto_increment)`. Typed inserts return the assigned key and commit it with the batch. Handwritten entity descriptors must specify their identity policy. [#48](https://github.com/dragginzgame/ic-db/issues/48)

## [0.44.0] - 2026-11-30

### 🔄 Changed

- Generated entities and compiled store rosters expose declaration order for schema inspection. Handwritten `Entity` implementations must supply `FIELD_ORDER`, and manual `CompiledStore` literals must supply `field_order`.
- `FieldType` is now non-exhaustive. Downstream matches must include a fallback arm for future field types.
- Use `db help <command>` in the shell or `help <command>` in the console. Query and aggregate commands report malformed compound filters before starting the fixture.

## [0.43.1] - 2026-11-30

### ✨ Added

- Add `db explorer` to launch a schema-owner example from an application checkout.

## [0.43.0] - 2026-11-30

### 🔄 Changed

- Fresh v1 identifiers cover the row contract, live manifests, maintenance, schema copies, aggregate-job storage and group-page cursors. Earlier stores refuse intact. Existing data requires export with the previous binary and import into a fresh store.
- Use `quit` to leave the interactive console.

### 🎯 Qualification

- SQLite is now the sole external database reference. The qualification workspace resolves from registry and local packages. IC DB retains its installed query workloads and indexed-entity Wasm budget. [IC DB #39](https://github.com/dragginzgame/ic-db/issues/39)

## [0.42.5] - 2026-11-29

See the [historical changelog](https://github.com/dragginzgame/ic-db/blob/585db8bd8881543bd8fccc341ecdcac8761fee3e/releases/history.md).
