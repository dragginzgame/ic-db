# Schema authoring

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
transition as renaming it. The [schema-owner fixture](../../qualification/ic-db-schema-owner-producer/src/model/mod.rs)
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

Run the [application mount example](../../qualification/ic-db-schema-owner-consumer/examples/application_mount/main.rs)
from the repository root. It inserts an audit event, drops the session, and reads it back by
both primary key and unique revision index after reopening. The [fixture host](../../qualification/ic-db-schema-owner-consumer/examples/application_mount/host.rs)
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

The [schema build script](../../qualification/ic-db-m1-records-schema/build.rs),
[schema library](../../qualification/ic-db-m1-records-schema/src/lib.rs) and
[records canister manifest](../../qualification/ic-db-m1-records-canister/Cargo.toml)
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
once. A store admits up to 256 entities. Its entities can use any number of reachable named types within the schema fingerprint format’s 32-bit count.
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
and canister. The [Explorer integration guide](../../crates/ic-db-explorer/README.md#data-view-and-host-transport)
describes the callback and local fixture adapter. Canic provides the opt-in `mount_db_browse!` endpoint. [Canic mount implementation](https://github.com/dragginzgame/canic/blob/339291c9566a4d7d859a27b486578018710b7945/crates/canic/src/db/browse/mount.rs)


### Inspect application types with IC Wire

Endpoint inspection belongs to the Canic adapter. Declare request and reply
fields there and convert to database types in the handler. For example, a
ULID-backed ID uses a 16-byte array, and a continuation uses
`canic::method::Bytes<{ ic_db::QueryCursor::MAX_ENCODED_BYTES }>`. Use
`Id::from_key` with the admitted key and `QueryCursor::from_bytes` on input.
The [pagination fixture](../../qualification/ic-db-wire-schema-probe/src/main.rs)
checks the binary contract and exercises the generated TypeScript client.

When upgrading, remove the `ic-db/wire` Cargo feature and the `wire` option on
`entity`, `record`, `enum_`, `newtype`, `list`, `set` and `map` declarations.
These options previously supplied endpoint metadata. Database declarations
continue to generate Serde implementations. Preserve public field order, enum
tags, scalar representations and bounds in the adapter’s request and reply types.
