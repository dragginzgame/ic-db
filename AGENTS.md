# IC DB local instructions

Apply the reviewed [Toko Tooling baseline](TOKO-TOOLING.md).
This overlay owns local authority, product boundaries and qualification choices.

## Authority and scope

- IC DB is independent. The frozen IcyDB checkout, repository, releases and data
  are outside this project's scope. Canic is read-only unless separately authorized.
- **Deploy, ship, or release** authorizes the verified source and tag on
  `dragginzgame/ic-db` main and crates.io publication. Use the Makefile’s
  `CARGO_PUBLISH_PACKAGES` selection. The default `db` group includes the CLI.
  `RELEASE_GROUP=explorer` selects the independently versioned browser crate.
  Each group owns its changelog under `releases/`. Publish the selected group from
  its verified tag and confirm each selected version in the registry. Qualification
  packages stay private. Honor explicit source-only requests. Live-canister deployment
  and runtime migration each require separate authorization.
- Read the opening status and affected sections of the
  [system design](docs/design/ic-db-system-design.md), not its entire historical
  evidence inventory on every task. Its delivery section owns implemented scope,
  remaining milestone gates and current qualification limits.
- Build a multipurpose IC database. Toko is a tier-2 compatibility target, not
  the architecture, feature ceiling or milestone dependency. Authorized read-only
  research uses recorded GitHub revisions; do not restore its obsolete checkout.

## Product boundaries and contract owners

- Import `ic_db::design::prelude::*` wherever a Rust module or example declares
  IC DB schema types. Use unqualified schema attributes and import additional
  runtime APIs explicitly as needed. Follow the [schema authoring rules](docs/guides/schema.md#schema-authoring-rules)
  for reference field naming (`parent_id` for a stored parent ID) and entity option
  placement, including `timestamps` immediately after `fields(...)`.
- Use attribute-owned declarations with empty struct bodies and logical schema
  names/typed paths. Numeric storage handles stay internal. Renames require
  explicit transitions; do not infer identity from declaration order.
  Explain each removed attribute and its replacement or changed behavior.
- Retain broad bounded fluent queries, schema types, reference integrity and
  constrained resumable aggregation. SQL, joins and window functions are excluded.
  Ordinary result mapping uses Rust iterators, not engine callback hooks.
- IC DB owns database semantics, durable codecs, Serde values, compiled schema inspection
  and the local fixture console. IC Storage owns named stable-memory allocations and
  collections. Version durable changes and reject unsupported formats intact at open.
  Before 1.0, hard-cut superseded formats. Keep historical
  readers and automatic format promotion out of ordinary operations.
- Canic adapters own remote inspection, endpoint framing, transport DTOs, caller identity,
  guards, composition and endpoint qualification. Applications own authorization. Keep Canic and Wire out of
  all published IC DB crates, including the CLI. Standalone qualification uses Platform
  hooks and the CLI fixture codec. Wire belongs at Canic mounts and their clients.
- Qualification borrows PocketIC's original async client through Testkit with default
  features disabled. Explicitly prepare the released `ic-testkit-server` launcher,
  which owns the server for a command bounded to one hour. Preserve per-attempt
  diagnostics and explicitly attempt instance deletion. Keep launcher bootstrap
  separate from the Testkit library and leave server lifecycle management with the launcher.
- The declaring crate owns the schema build script, build dependency and generated assembly.
  Follow the [shared schema example](docs/guides/schema.md#build-a-shared-schema-in-its-owning-crate).
  Consumers import the canister type and its `CompiledCanister::STORES`. When extracting a
  schema, remove all generation machinery from the consumer in the same patch. Register new
  import-only fixture pairs in the [ownership check](scripts/check-schema-builds.pl) and run
  `make schema-build-check` after build-script or build-dependency changes. Local schema
  owners may generate locally.
- The runtime and `ic-db-macros` publish in lockstep because generated code calls
  the runtime's hidden codec and schema helpers. Review the version-specific
  dependency-pinning exception when preparing a new product version.
- Keep two-stage schema expansion: Rust resolves paths, host-only registration
  collects declarations, then validation seals the graph and emits target data.
  Emit target-independent schema Rust. A generated `cfg` or `cfg_attr` needs a
  specific target-exclusive operation. IC DB owns the host registration gate
  so registration and `ctor` stay out of deployed Wasm.
- Hours-long maintenance and source-plus-target space are accepted. Preserve
  source/target identity, closed ordinary access during maintenance, rollback,
  supported cancellation, validated publication and retired-source custody.
  Do not add an inferred DDL planner, ordinary-write WAL or reset/reuse authority.
- Exact aggregates use per-entity revision invalidation and bounded retained
  jobs; continuous-write completion is not promised. Expiry/incompatible upgrades
  must retain supported cleanup. Capacity exhaustion refuses without automatic spill.

Read the owning design contract before changing its behavior:

| Work | Existing design owner |
| --- | --- |
| Authoring, names, types and durable admission | [Schema and identity](docs/design/ic-db-system-design.md#4-schema-and-identity-challenge-the-persisted-catalog) |
| Copy, cancellation, publication and source cleanup | [Schema maintenance](docs/design/ic-db-system-design.md#schema-maintenance-and-the-ddl-boundary) |
| Ordering, filtering, projection and aggregates | [Reads](docs/design/ic-db-system-design.md#5-reads-and-query-semantics) |
| Batches, defaults, managed time and recovery | [Writes](docs/design/ic-db-system-design.md#6-writes-commit-and-recovery) |
| Implemented CLI/record/query slices and open gates | [Delivery](docs/design/ic-db-system-design.md#9-delivery-and-deletion-gates) |
| Matched experiments and growth limits | [Measurement](docs/design/ic-db-system-design.md#10-measurement-and-qualification) |

## CLI and qualification

- Use Clap for Rust command-line arguments, including Explorer launchers and schema examples. Share typed value parsers with the fixture when an option crosses the transport boundary.
- `make db` installs the CLI to `~/.local` (`DB_INSTALL_PREFIX` overrides it);
  it must not launch the console. Put tutorials in `--help`, not normal output.
  Use actual implemented `db` commands for quick starts and identify fixture scope.
  The CLI uses admitted engine semantics; no SQL, client reducer, hidden restart,
  migration controller or second query engine. Production endpoints stay in Canic.
- Product, normal CLI and measurement builds must not expose qualification fault
  controls. Keep raw-byte/tuple oracles independent of product codecs. Failed
  resource checks must prove backing preservation and supported later progress.
- Use the [qualification guide](qualification/README.md) and owning design slice
  to select focused native/Wasm checks. `make m0-setup` explicitly prepares the
  simulator; `make m0-contracts` needs no server. Use current Canic protocol releases for active integration. Use SQLite as the sole external database reference. Run `make m2-sqlite-reference` for native comparisons.
- Measures are total uncompressed Wasm/code bytes, IC cycles and instructions;
  native time is not IC performance proof. Keep complete, matched write journeys
  and cold/post-upgrade/warm costs separate. Use the [qualification index](qualification/README.md#sqlite-reference-and-ic-db-measurements) for commands and [measurements](qualification/measurements.md) for recorded results.
- Budget 8 KiB (8,192 uncompressed Wasm bytes) per added reachable entity.
  Use the matched 8-to-32-entity slope at fixed operations and build settings.
  Below budget, prioritize measured query and write costs. Preserve reachable
  behavior and report instruction or cycle tradeoffs alongside size savings.
- Storage source changes needed for this experimental integration are authorized.
  Preserve concurrent sibling work and follow Storage's local instructions; this
  permission does not authorize sibling publication or deployment.
- After each patch, review its responsibility and callers for drift; remove new
  sediment in the same scope without broadening tests. Report responsibility,
  durable-state and representation changes, with LOC only when requested.

## Local commands and presentation

Follow the [release scope and recovery contract](docs/operations/development.md#validation-scope-and-recovery)
for gate selection, orchestration checks and interrupted batches. Keep release
verification and recovery in the shared runner.

`make check`, `make clippy`, `make test` and `make doc` select the runtime and schema
macro crates. See the [development guide](docs/operations/development.md#development)
for tooling setup and other checks. Use `make fmt` and `make fmt-check` after
code or manifest edits.

Present local HTML through a verified, reachable local HTTP URL, not a filesystem
or editor link. Keep examples executable and claims bounded to actual evidence.
