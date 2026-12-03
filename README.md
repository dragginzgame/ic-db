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

Start with `db.query::<E>()`, apply predicates and ordering, choose the result shape, then call a terminal. Use `fetch()` for a page, `top(n)` for ranked winners, and `try_one()` when a second match should be an error.

| Task | Methods |
| --- | --- |
| Look up by key | `get`, `get_unique`, `get_many(&keys).fetch()`. Bulk lookup also supports `select` and preserves input order, duplicates and misses. |
| Match rows | `by_id`, `eq`, `eq_if_some`, `ne`, `lt`, `lte`, `gt`, `gte`. Use `filter(field, comparison, value)` for the general form. |
| Combine conditions | `filter_any`, `filter_in`, `filter_not_in`, `filter_fields`, `filter_length`, `filter_present`, `filter_absent`, `filter_range`, `filter_between`, `filter_not_between`, `filter_ulid_time` |
| Order and bound | `using_index`, `order_asc`, `order_desc`, `order_by`, `reverse_order`, `distinct`, `limit`, `work_limit`, `after` |
| Project | `select(closure)` returns a column or a tuple of two to four columns. `select_as::<R>()` returns a named record. |
| Read results | `fetch`, `top`, `first`, `try_one`, `collect_bounded`. Use `keys()` on the entity query for primary keys. `explain()` inspects the plan with the `explain` Cargo feature. |
| Write | `insert`, `insert_input`, `insert_if_absent`, `replace`, `upsert`, `delete`. Build generated inputs with `E::insert()` and field setters. |
| Write atomically | `batch::<Store>()` on a mounted session. Stage with `insert`, `insert_input`, `replace`, `upsert`, `delete`, or `delete_page`, then `commit()` or `commit_returning::<E>(key)`. |

<details>
<summary>Aggregate and retained-job methods</summary>

| Task | Methods |
| --- | --- |
| Test or count | `exists`, `has_at_least`, `count`, `count_field`, `count_distinct`, `count_validated`, `count_index_entries`. Use `count_page` for a live partial count with a continuation. |
| Measure | `min`, `max`, `sum`, `avg`. A single selected column also exposes `min()` and `max()`. |
| Group | `group_count`, `group_count_field`, `group_count_distinct`, `group_min`, `group_max`, `group_sum`, `group_avg`, `group_summary` |
| Filter or order completed groups | `filter_groups`, `filter_groups_any`, `filter_summary`, `filter_summary_any`, `order_groups` |
| Work across messages | After `retained()`, select `count`, `count_field`, `count_distinct`, `distinct`, any measure, or any grouped operation above. Call `start(&mut jobs, now, expires)`, then reconstruct the selection and call `resume(&mut jobs, &handle, sequence, now)`. Job storage exposes `cancel` and `cleanup_expired`. |

Grouped and DISTINCT operations accept `.page(size, after).resume(…)`. Page size controls one response. For grouped operations, `limit` caps the complete selected result. Retained DISTINCT defaults to 32 keys per response and refuses a nondefault query row limit. [Retained aggregate examples](docs/guides/runtime.md#retained-aggregate-jobs)

</details>

For bounds, result types and worked examples, see the [runtime guide](docs/guides/runtime.md#fluent-queries). Run `make doc` for the full Rust signatures from this checkout.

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
