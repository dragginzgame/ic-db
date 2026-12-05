# IC DB

IC DB is an embedded Rust database for Internet Computer canisters. Use it when a canister owns structured records that must survive upgrades and you know how callers will look them up. Declare entities and indexes in Rust, write related changes atomically in one store, and page through records with typed queries.

## Does it fit?

- **Reads.** Fluent queries support primary and secondary keys, filters, projections and resumable aggregates. A page has a work budget as well as a result limit. A selective filter can return an empty page with a continuation. SQL, joins and window functions are outside the engine’s scope.
- **Writes.** One atomic batch admits up to 512 mutations and 128 KiB of encoded new rows. An entity defaults to a 16 KiB encoded row limit and can declare up to 128 KiB. Strong references enforce integrity within one store.
- **Upgrades.** Opening a store checks the compiled schema against its durable fingerprint. Plan an explicit migration for incompatible changes. IC DB is pre-1.0.

## Run a database example

From this checkout, run the maintained host example with the repository’s pinned Rust toolchain. It uses in-memory backing and runs without a canister or PocketIC.

```sh
cargo run --locked --manifest-path qualification/Cargo.toml -p ic-db-schema-owner-consumer --example application_mount
```

The schema crate declares an audit event with a numeric primary key and a second way to find the row by revision. [Schema source](qualification/ic-db-schema-owner-producer/src/model/mod.rs)

```rust
use ic_db::design::prelude::*;

#[entity(
    store = AuditStore,
    pk(field = "id"),
    index(field = "revision", unique),
    fields(
        field(name = "revision", value(item(is = "Revision"))),
        field(name = "id", value(item(prim = "Nat64")))
    )
)]
pub struct AuditEvent {}
```

The application inserts event 42 at revision 9, drops its database handle, and reopens the same backing. It checks both the primary key and the generated unique-index query. A successful run exits silently after the assertions pass. [Runnable example](qualification/ic-db-schema-owner-consumer/examples/application_mount/main.rs)

```rust
assert_eq!(db.get::<AuditEvent>(42)?, Some(event.clone()));
assert_eq!(
    db.get_unique(&AuditEventByRevision { revision: Revision(9) })?,
    Some(event)
);
```

## Fluent Rust API

Start with `db.query::<E>()`, apply filters and ordering, then choose a terminal.
Use `fetch()` for a page and pass its continuation to `after`. Use `top(n)` for
ranked winners and `try_one()` when a second match should be an error.
For atomic writes on a mounted `CanisterSession`, use `db.batch()` and finish with
`batch.commit()`. On a standalone `Database`, stage writes in `ic_db::Batch::new()`
and pass the batch to `db.commit(batch)`.

The runtime guide covers [filters, ordering and projection](docs/guides/runtime.md#fluent-queries),
[retained aggregate jobs](docs/guides/runtime.md#retained-aggregate-jobs) and
[keys, references and writes](docs/guides/runtime.md#keys-references-and-writes).
Run `make doc` for Rust API signatures from this checkout.

## Where to go next

| To… | Start here |
| --- | --- |
| Define your own store, entities and indexes | [Schema authoring and build setup](docs/guides/schema.md) |
| Filter and page through rows, batch writes or migrate a store | [Database runtime](docs/guides/runtime.md) |
| Browse a fixture in your browser, or inspect your application’s compiled schema | [Explorer](crates/ic-db-explorer/README.md) |
| Query the local fixture interactively | [CLI setup and commands](docs/guides/console.md) |
| Run SQLite comparisons or measure a workload on PocketIC | [Qualification command index](qualification/README.md) |
| Build, test or release the packages | [Development and releases](docs/operations/development.md) |

[System design and delivery status](docs/design/ic-db-system-design.md#9-delivery-and-deletion-gates) · [DB changelog](releases/db/CHANGELOG.md) · [Toko Studios Network Licence 1.1](LICENSE.md)
