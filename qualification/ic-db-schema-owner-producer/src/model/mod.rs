//! The directory schema, organised by domain.

/// Account directory.
pub mod hub;

/// Shard records.
pub mod shard;

use ic_db::design::prelude::*;

///
/// Hub
/// Owns the account directory and its audit store.
///

#[canister]
pub struct Hub {}

///
/// Accounts
/// Stores the directory’s user and entry records.
///

#[store(
    canister = Hub,
    key = "probe.account.v1"
)]
pub struct Accounts {}

///
/// AuditStore
/// Stores audit events for the hub.
///

#[store(
    canister = Hub,
    key = "probe.audit.v1"
)]
pub struct AuditStore {}

///
/// Shard
/// Owns the shard’s record store.
///

#[canister]
pub struct Shard {}

///
/// ShardStore
/// Stores records owned by the shard.
///

#[store(
    canister = Shard,
    key = "probe.shard.v1"
)]
pub struct ShardStore {}

///
/// Revision
/// Revision number shared by hub audit events and shard records.
///

#[newtype(item(prim = "Nat64"))]
pub struct Revision {}

///
/// AuditEvent
/// Records the revision associated with a hub audit event.
///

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

///
/// ShardRecord
/// Records the revision associated with a shard record.
///

#[entity(
     store = ShardStore,
    pk(field = "id"),
    fields(
        field(name = "id", value(item(prim = "Nat64"))),
        field(name = "revision", value(item(is = "Revision")))
    )
)]
pub struct ShardRecord {}

/// The Rust module path is independent of the generated database namespace.
pub mod generation {
    use ic_db::design::prelude::*;

    /// Audit event in the Generation namespace.
    #[entity(store = super::AuditStore, namespace = "Generation", pk(field = "id"),
        fields(field(name = "id", value(item(prim = "Nat64")))))]
    pub struct AuditEvent {}
}

/// References another namespace through an imported Rust type.
pub mod editor {
    use super::generation::AuditEvent as SourceEvent;
    use ic_db::design::prelude::*;

    /// Audit event in the Editor namespace.
    #[entity(store = super::AuditStore, namespace = "Editor", pk(field = "id"),
        index(field = "source_id"),
        fields(field(name = "id", value(item(prim = "Nat64"))),
               field(name = "source_id", value(item(prim = "Nat64")), references(entity = "SourceEvent"))))]
    pub struct AuditEvent {}
}

/// Historical user IDs retained in the audit store.
pub mod history {
    use ic_db::design::prelude::*;

    /// Snapshot item in a bounded receipt list.
    #[record(fields(field(name = "user_id", value(item(prim = "Nat64")))))]
    pub struct Item {}

    /// Shares its logical name with the live account entity in another store.
    #[entity(
        store = super::AuditStore,
        pk(field = "id"),
        fields(
            field(name = "id", value(item(prim = "Nat64"))),
            field(name = "user_id", value(item(prim = "Nat64")), references(entity = "super::hub::User", weak)),
            field(name = "event_id", value(opt, item(prim = "Nat64")), references(entity = "super::generation::AuditEvent", weak)),
            field(name = "user_ids", value(many, max_items = 8, item(prim = "Nat64")), references(entity = "super::hub::User", weak)),
            field(name = "items", value(many, max_items = 8, item(is = "Item")), references(member = "user_id", entity = "super::hub::User", weak))
        )
    )]
    pub struct User {}
}
