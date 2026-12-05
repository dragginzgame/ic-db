# Producer-owned schema tree

The [producer build script](../../ic-db-schema-owner-producer/build.rs) uses `ic_db::build_schema!(model => build_db_schema)` and calls the generated function from `main`.
Rust compiles [the declarations](../../ic-db-schema-owner-producer/src/model/mod.rs) for host collection.
The generator validates each store and writes a roster per declared canister. Only
the [producer library](../../ic-db-schema-owner-producer/src/lib.rs) includes that output with `ic_db::include_schema!()`. The
[canister](../../ic-db-schema-owner-consumer/src/lib.rs) selects the hub roster through a renamed Cargo dependency. The hub has two
stores and the shard has one. The native host test installs and reopens both hub
stores on a shared stable-memory backing, and checks single-store shard reopen through the same session API. It has no schema build step.

The mutation probe verifies that entities in different modules can belong to the same declared store, that a
reference between children is valid, and that an incompatible reference key or
duplicate logical identity is refused. Adding an entity changes the fingerprint;
moving it inside the tree or re-exporting a type preserves the contract. Missing
target types and target-only additions in the tree fail compilation. Native
admission also checks reopening a stored row and refuses a schema that omits
one entity.

The [mount example](../../ic-db-schema-owner-consumer/examples/application_mount/main.rs)
inserts an audit event and reopens it by primary key and unique index. Its tests
also check that a missing lease or incompatible store schema preserves the backing.
Run them from the repository root with
`cargo test --locked --manifest-path qualification/Cargo.toml -p ic-db-schema-owner-consumer --example application_mount`.
Splitting a populated store across allocations requires an explicit data transition.

Cargo’s build-script environment applies across the producer package. Auxiliary
targets declaring entities under the same top-level module name are subject to
the same membership check.

```sh
make schema-build-check
python3 qualification/experiments/schema-owner/probe.py
make m0-setup
IC_DB_SCHEMA_OWNER_ARTIFACTS="$PWD/qualification/target/schema-owner" bash scripts/with-pocketic.sh cargo test --locked --manifest-path qualification/Cargo.toml -p ic-db-m0-rollback-driver --test schema_owner selected_schema_on_replica -- --exact
```

The mutation probe builds baseline and drift Wasms for the
[PocketIC driver](../../ic-db-m0-rollback-driver/tests/schema_owner.rs).
The driver checks each canister’s entity count and verifies that changing the hub
key type on the Wasm target causes a host/target fingerprint mismatch.

Run `python3 qualification/experiments/schema-owner/editor.py /path/to/rust-analyzer`
with the VS Code extension’s server to check editor diagnostics. The isolated
consumer uses default Cargo cfgs. The probe checks generated newtype hover,
active entity/store/canister declarations, and a genuinely inactive control.
