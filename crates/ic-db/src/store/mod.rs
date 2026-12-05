//! Shared commit and traversal over one supplier-owned collection.
//! Typed codecs stay at the boundary; no executor is generated per entity.

mod maintenance;
mod query;

use crate::{
    __private::RowInfo, Entity, EntitySchema, Error, FieldType, IndexValue, PrimaryKey, Schema,
    UniqueKey, key, primary::RowKey, store_key::StoreKey,
};
use ic_storage::{
    Memory, RuntimeMemory,
    adapter::{MapIter, StableBTreeMap},
};
pub use maintenance::{
    CopyStatus, CopyStep, Maintenance, RetiredSource, SchemaCopy, SchemaTransition,
};
pub(crate) use query::QuerySource;
#[cfg(feature = "explain")]
pub use query::explain;
pub use query::{
    Aggregate, AggregateJobs, BrowseEntity, BrowseFrom, BrowsePage, BrowseValue, Column,
    Comparison, CountPage, GetMany, GroupCount, GroupCursor, GroupOrder, GroupPage, GroupSummaries,
    GroupSummary, GroupSummaryPage, GroupValue, JobHandle, JobOutcome, JobStep, NamedRecord,
    OrderTerm, Query, QueryCursor, QueryOperand, QueryPage, RetainedCount, RetainedGroups,
    RetainedQuery, RetainedValue, SelectColumns, SelectedGetMany, SelectedQuery, Selection,
    SortDirection, SummaryMeasure, TopRows,
};
use std::collections::{BTreeMap, BTreeSet};

/// Identifier at the start of every current live store manifest.
pub const MANIFEST_FORMAT: &str = "ICMF0001";
const MAX_PAGE_ROWS: usize = 32;
const MAX_BATCH_BYTES: usize = 128 * 1024;
type Map<M> = StableBTreeMap<StoreKey, Vec<u8>, M>;
type BulkRowVisitor<'a> = dyn FnMut(usize, &[u8]) -> Result<(), Error> + 'a;

// Share supplier advancement and physical-key decoding without buffering a page
// or moving the typed row/key consistency check out of the public terminal.
#[inline(never)]
fn next_primary<M: Memory>(
    entries: &mut MapIter<'_, StoreKey, Vec<u8>, M>,
    prefix: &[u8],
    entity: &EntitySchema,
) -> Result<Option<(RowKey, Vec<u8>)>, Error> {
    let Some(entry) = entries
        .next()
        .filter(|entry| entry.key().starts_with(prefix))
    else {
        return Ok(None);
    };
    let id = entity.decode_key(&entry.key()[ENTITY_PREFIX_BYTES..])?;

    Ok(Some((id, entry.into_value())))
}

fn decode_primary<E: Entity>(bytes: &[u8], key: E::Key) -> Result<E, Error> {
    let row = E::decode(bytes)?;
    if row.key() != key {
        return Err(Error::Corrupt);
    }

    Ok(row)
}

// A partially filled page has already consumed the first entry outside the prefix.
fn more_in_prefix<M: Memory>(
    entries: &mut MapIter<'_, StoreKey, Vec<u8>, M>,
    prefix: &[u8],
    count: usize,
    limit: usize,
) -> bool {
    count == limit
        && entries
            .next_key()
            .is_some_and(|key| key.starts_with(prefix))
}

// The index value is already the encoded primary key. Validate its exact type
// and framing before using those same bytes to address the owner.
fn read_index_owner<M: Memory>(
    map: &Map<M>,
    entity: &EntitySchema,
    encoded: &[u8],
) -> Result<(RowKey, Vec<u8>), Error> {
    let owner = entity.decode_key(encoded)?;
    let key = prefix(ROW_TAG, entity.id, encoded);
    let row = map.get(&StoreKey::new(key)?).ok_or(Error::Corrupt)?;

    Ok((owner, row))
}

// Validate a physical index entry against its stored owner when the caller needs
// only the integrity result. Query scans already have the inspected fields.
fn validate_index_owner<M: Memory>(
    map: &Map<M>,
    entity: &EntitySchema,
    key: &[u8],
    encoded_owner: &[u8],
) -> Result<(), Error> {
    let (owner, row) = read_index_owner(map, entity, encoded_owner)?;
    validate_index_entry(entity, &entity.inspect_row(&row)?, owner, key)
}

struct IndexedRow {
    index_key: StoreKey,
    owner: RowKey,
    bytes: Vec<u8>,
}

// The typed caller checks the decoded row's index components against this key.
#[inline(never)]
fn next_index<M: Memory>(
    map: &Map<M>,
    entries: &mut MapIter<'_, StoreKey, Vec<u8>, M>,
    prefix: &[u8],
    entity: &EntitySchema,
) -> Result<Option<IndexedRow>, Error> {
    let Some(entry) = entries
        .next()
        .filter(|entry| entry.key().starts_with(prefix))
    else {
        return Ok(None);
    };
    let (key, owner) = entry.into_pair();
    let (id, bytes) = read_index_owner(map, entity, &owner)?;

    Ok(Some(IndexedRow {
        index_key: key,
        owner: id,
        bytes,
    }))
}

#[inline(never)]
fn index_prefix_key(
    entity: &EntitySchema,
    index: &str,
    values: &[IndexValue<'_>],
    limit: usize,
) -> Result<StoreKey, Error> {
    let index = entity.index_by_name(index).ok_or(Error::InvalidSchema)?;
    if values.is_empty() || !(1..=MAX_PAGE_ROWS).contains(&limit) {
        return Err(Error::Limit);
    }

    StoreKey::new(admit_index_prefix(entity, index, values)?)
}

// Both ordinary batches and complete-target migration validation derive present
// references from the same admitted reverse-index components.
fn collect_references(
    schema: &Schema,
    entity: &EntitySchema,
    info: &RowInfo,
    required: &mut BTreeSet<(u32, RowKey)>,
) -> Result<(), Error> {
    for (index, encoded) in entity.indexes.iter().zip(&info.indexes) {
        if let Some(target) = index.reference {
            let target = schema.entity_by_name(target).ok_or(Error::Corrupt)?;
            required.insert((
                target.id,
                target.decode_key(encoded.as_deref().ok_or(Error::Corrupt)?)?,
            ));
        }
    }
    for field in entity.fields {
        if let Some(reference) = field.reference {
            let Some(reverse_index) = reference.index else {
                required.insert((reference.entity, RowKey::Single(info.key.components()[0])));
                continue;
            };
            if matches!(field.value, FieldType::List { .. }) {
                required.extend(
                    info.list_links
                        .iter()
                        .filter(|(index, _)| *index == reverse_index)
                        .map(|(_, key)| (reference.entity, *key)),
                );
                continue;
            }
            let position = entity
                .indexes
                .iter()
                .position(|index| index.id == reverse_index)
                .ok_or(Error::Corrupt)?;
            let mut bytes = info
                .indexes
                .get(position)
                .and_then(Option::as_ref)
                .map(Vec::as_slice)
                .ok_or(Error::Corrupt)?;
            let source = entity.reference_source(field, &entity.indexes[position])?;
            if source.optional {
                // Absence has no target; zero remains an ordinary target key.
                match bytes.split_first() {
                    Some((0, _)) => continue,
                    Some((1, rest)) => bytes = rest,
                    _ => return Err(Error::Corrupt),
                }
            }
            let target = RowKey::Single(crate::primary::KeyComponent::read(
                &mut bytes,
                source.value,
            )?);
            required.insert((reference.entity, target));
        }
    }

    Ok(())
}

fn validate_reference_target<M: Memory>(
    map: &Map<M>,
    schema: &Schema,
    entity: u32,
    id: RowKey,
) -> Result<(), Error> {
    let bytes = map
        .get(&row_key(entity, id))
        .ok_or(Error::ReferenceViolation)?;
    let entity = schema.entity_by_id(entity).ok_or(Error::Corrupt)?;
    if entity.inspect_row(&bytes)?.key != id {
        return Err(Error::Corrupt);
    }

    Ok(())
}

fn manifest_key() -> StoreKey {
    StoreKey::new(vec![0]).expect("manifest key fits")
}

fn live_manifest(schema: [u8; 32], incarnation: [u8; 16]) -> Vec<u8> {
    let mut bytes = MANIFEST_FORMAT.as_bytes().to_vec();
    bytes.extend(schema);
    bytes.extend(incarnation);

    bytes
}

/// A bounded synchronous batch; preparation is internal to `Database::commit`.
#[derive(Default)]
pub struct Batch {
    operation_time: Option<crate::Timestamp>,
    mutations: Vec<Mutation>,
    bytes: usize,
}
struct Mutation {
    entity: &'static EntitySchema,
    kind: Kind,
}
impl Mutation {
    fn key(&self) -> RowKey {
        match &self.kind {
            Kind::Put(_, row) => row.info.key,
            Kind::Delete(key) => *key,
        }
    }
    // An absent deletion needs no index or entity-state work.
    fn prepare_row(
        &mut self,
        old: Option<&[u8]>,
        time: Option<crate::Timestamp>,
    ) -> Result<bool, Error> {
        match (&self.kind, old) {
            (
                Kind::Put(WriteMode::Insert | WriteMode::Issued | WriteMode::CopyInsert(_), ..),
                Some(_),
            ) => {
                return Err(Error::Exists);
            }
            (Kind::Put(WriteMode::Upsert, ..), None) if self.entity.auto_increment => {
                return Err(Error::ManagedField);
            }
            (Kind::Put(WriteMode::Replace, ..), None) => return Err(Error::Missing),
            (Kind::Delete(_), None) => return Ok(false),
            _ => {}
        }
        if self.entity.has_managed() {
            match &mut self.kind {
                Kind::Put(WriteMode::CopyInsert(expected), row) => {
                    if crate::managed::values(self.entity, &row.bytes)? != *expected {
                        return Err(Error::ManagedField);
                    }
                }
                Kind::Put(mode, row) => row.save_managed(
                    self.entity,
                    old,
                    matches!(mode, WriteMode::Upsert),
                    time.ok_or(Error::MissingOperationTime)?,
                )?,
                Kind::Delete(_) => {}
            }
        }
        Ok(true)
    }
}
// One synchronous commit owns these proposed changes until final-state validation succeeds.
#[derive(Default)]
struct BatchPreparation {
    targets: BTreeSet<StoreKey>,
    removes: BTreeSet<StoreKey>,
    writes: BTreeMap<StoreKey, Vec<u8>>,
    unique: BTreeSet<StoreKey>,
    // Apply each entity's net delta after staging every row in the batch.
    entities: BTreeMap<u32, PendingEntityState>,
    required: BTreeSet<(u32, RowKey)>,
    deleted: Vec<(u32, RowKey)>,
}

impl BatchPreparation {
    fn stage<'a, M: Memory>(
        &mut self,
        db: &'a Database<M>,
        mut mutation: Mutation,
        operation_time: Option<crate::Timestamp>,
        selected: Option<&mut ReturningRow<'_>>,
        index_runs: &mut DeleteIndexRuns<'a, M>,
    ) -> Result<(), Error> {
        index_runs.begin(&mutation, self.deleted.last());
        db.schema.admits(mutation.entity)?;
        let key = row_key(mutation.entity.id, mutation.key());
        if !self.targets.insert(key.clone()) {
            return Err(Error::DuplicateTarget);
        }
        let old = db.map.get(&key);
        if !mutation.prepare_row(old.as_deref(), operation_time)? {
            return Ok(());
        }
        if let Kind::Put(_, row) = &mutation.kind
            && let Some(selected) = selected
            && selected.entity == mutation.entity.id
            && *selected.key == row.info.key
        {
            (selected.decode)(&row.bytes)?;
        }
        // Admit complete after-image keys even when the row is a no-op.
        // Retain these buffers for publication instead of encoding twice.
        let mut after_indexes = match &mutation.kind {
            Kind::Put(_, row) => index_entries(mutation.entity, &row.info)?,
            Kind::Delete(_) => Vec::new(),
        };
        let pending = match self.entities.entry(mutation.entity.id) {
            std::collections::btree_map::Entry::Occupied(entry) => entry.into_mut(),
            std::collections::btree_map::Entry::Vacant(entry) => entry.insert(PendingEntityState {
                state: read_entity_state(&db.map, mutation.entity)?,
                changed: false,
                delta: 0,
            }),
        };
        pending.admit_identity(&mutation)?;
        if let (Kind::Put(_, row), Some(old)) = (&mutation.kind, &old)
            && &row.bytes == old
        {
            return Ok(());
        }
        if let Some(old) = &old {
            reconcile_indexes(
                &db.map,
                &mutation,
                old,
                &mut after_indexes,
                &mut self.removes,
                index_runs,
            )?;
        }
        pending.changed = true;
        pending.delta += match &mutation.kind {
            Kind::Put(..) => i64::from(old.is_none()),
            Kind::Delete(_) => -1,
        };
        match mutation.kind {
            Kind::Delete(id) => {
                self.deleted.push((mutation.entity.id, id));
                self.removes.insert(key);
            }
            Kind::Put(mode, EncodedRow { bytes, info }) => {
                self.writes.insert(key, bytes);
                for IndexEntry {
                    key,
                    unique: is_unique,
                } in after_indexes
                {
                    if is_unique && !self.unique.insert(key.clone()) {
                        return Err(Error::UniqueViolation);
                    }
                    self.writes.insert(key, info.key.encode());
                }
                // Private migration inserts may precede their targets. The frozen
                // complete target validates references before it can be published.
                if !matches!(mode, WriteMode::CopyInsert(_)) {
                    collect_references(&db.schema, mutation.entity, &info, &mut self.required)?;
                }
            }
        }
        Ok(())
    }
}

struct PreparedBatch {
    removes: BTreeSet<StoreKey>,
    writes: BTreeMap<StoreKey, Vec<u8>>,
}
enum UniqueDecision {
    Apply,
    AlreadyPresent,
}

///
/// ConflictTarget
/// The unique index whose existing owner can skip a conditional insert.
///
#[derive(Clone, Copy)]
struct ConflictTarget<'a> {
    entity: &'a EntitySchema,
    prefix: &'a [u8],
}

struct ReturningRow<'a> {
    entity: u32,
    key: &'a RowKey,
    decode: &'a mut dyn FnMut(&[u8]) -> Result<(), Error>,
}

enum WriteMode {
    Insert,
    Replace,
    Upsert,
    Issued,
    CopyInsert([Option<crate::Timestamp>; 2]),
}

enum Kind {
    Put(WriteMode, EncodedRow),
    Delete(RowKey),
}

struct EncodedRow {
    bytes: Vec<u8>,
    info: RowInfo,
}

impl EncodedRow {
    // Keep encoding and key extraction together so compatible layouts can share them.
    #[inline(never)]
    fn from_entity<E: Entity>(row: &E) -> Result<Self, Error> {
        let bytes = row.encode()?;
        if bytes.len() > E::SCHEMA.max_row_bytes {
            return Err(Error::Limit);
        }
        Ok(Self {
            bytes,
            info: row.__row_info(),
        })
    }

    fn save_managed(
        &mut self,
        entity: &EntitySchema,
        old: Option<&[u8]>,
        upsert: bool,
        time: crate::Timestamp,
    ) -> Result<(), Error> {
        if crate::managed::save(entity, &mut self.bytes, old, upsert, time)? {
            self.info = entity.inspect_row(&self.bytes)?;
        }

        Ok(())
    }
}

impl Batch {
    /// Maximum number of staged row mutations per atomic commit.
    /// The independent 128 KiB limit on encoded new-row payload also applies.
    pub const MAX_MUTATIONS: usize = 512;

    /// Begin an empty batch without persistent effects.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Number of additional row mutations this batch can stage within its row limit.
    /// Inserts, replacements and upserts must also fit the remaining payload-byte budget.
    #[must_use]
    pub fn remaining_mutations(&self) -> usize {
        Self::MAX_MUTATIONS - self.mutations.len()
    }

    /// Supply a deterministic clock value in qualification fixtures.
    #[cfg(feature = "test-support")]
    #[must_use]
    pub fn at_for_test(time: crate::Timestamp) -> Self {
        Self {
            operation_time: Some(time),
            ..Self::default()
        }
    }

    /// Insert a typed record. Primary-key/uniqueness admission happens at commit.
    /// # Errors
    /// For managed fields, use `insert_input`. For auto-increment keys, use
    /// [`Database::stage_insert`]. Encoding and batch capacity errors also refuse the insert.
    pub fn insert<E: Entity>(&mut self, row: &E) -> Result<(), Error> {
        if E::SCHEMA.auto_increment || E::SCHEMA.has_managed() {
            return Err(Error::ManagedField);
        }

        self.put(row, WriteMode::Insert)
    }

    /// Resolve a typed insert input, append it to this batch and return its full row.
    /// This is preparation, not a commit; the returned row is not yet persistent.
    /// Explicit `None` remains absence, while omitted fields select their declared
    /// literal default or optional absence. An omitted ULID primary key is issued
    /// from the local stream at the operation time. No defaults run during replacement.
    /// # Errors
    /// Refuses missing required values, field/row bounds or batch capacity.
    /// A refused input appends no mutation to the batch. For an auto-increment key,
    /// use the owning store’s `stage_insert` or its mounted batch.
    pub fn insert_input<I: crate::InsertInput>(&mut self, input: I) -> Result<I::Entity, Error> {
        self.materialize(input, None)
    }

    fn materialize<I: crate::InsertInput>(
        &mut self,
        input: I,
        identity: Option<u64>,
    ) -> Result<I::Entity, Error> {
        if I::Entity::SCHEMA.auto_increment != identity.is_some() {
            return Err(Error::ManagedField);
        }
        let time = *self
            .operation_time
            .get_or_insert_with(crate::Timestamp::now);
        let row = input.__into_entity(Some(time), identity)?;
        self.put(
            &row,
            if identity.is_some() {
                WriteMode::Issued
            } else {
                WriteMode::Insert
            },
        )?;

        Ok(row)
    }

    /// Replace an existing typed record, retaining its primary key.
    /// Managed fields must echo the current stored values; commit sets update time
    /// only on a real change. Queuing a replacement does not produce a committed row.
    /// # Errors
    /// Refuses encoding or batch capacity before mutation.
    pub fn replace<E: Entity>(&mut self, row: &E) -> Result<(), Error> {
        self.save(row, WriteMode::Replace)
    }

    /// Queue a full row for insertion or replacement by primary key. Managed
    /// times are assigned by the database. Defaults and key generation do not run.
    /// # Errors
    /// Refuses encoding or batch capacity. Commit enforces ordinary constraints.
    pub fn upsert<E: Entity>(&mut self, row: &E) -> Result<(), Error> {
        self.save(row, WriteMode::Upsert)
    }

    fn save<E: Entity>(&mut self, row: &E, mode: WriteMode) -> Result<(), Error> {
        if E::SCHEMA.has_managed() {
            self.operation_time
                .get_or_insert_with(crate::Timestamp::now);
        }
        self.put(row, mode)
    }

    /// Delete the matching row if present. An absent key has no effect.
    /// # Errors
    /// Refuses batch capacity before persistent mutation.
    pub fn delete<E: Entity>(&mut self, key: impl Into<crate::Id<E>>) -> Result<(), Error> {
        self.delete_key(E::SCHEMA, key.into().key().into_row_key())
    }

    #[inline(never)]
    fn delete_key(&mut self, entity: &'static EntitySchema, key: RowKey) -> Result<(), Error> {
        self.push(
            Mutation {
                entity,
                kind: Kind::Delete(key),
            },
            0,
        )
    }

    fn put<E: Entity>(&mut self, row: &E, mode: WriteMode) -> Result<(), Error> {
        self.put_encoded(E::SCHEMA, mode, EncodedRow::from_entity(row))
    }

    #[inline(never)]
    fn put_encoded(
        &mut self,
        entity: &'static EntitySchema,
        mode: WriteMode,
        row: Result<EncodedRow, Error>,
    ) -> Result<(), Error> {
        let row = row?;
        let len = row.bytes.len();
        self.push(
            Mutation {
                entity,
                kind: Kind::Put(mode, row),
            },
            len,
        )
    }

    fn push(&mut self, mutation: Mutation, bytes: usize) -> Result<(), Error> {
        if self.remaining_mutations() == 0 || bytes > MAX_BATCH_BYTES - self.bytes {
            return Err(Error::Limit);
        }
        self.bytes += bytes;
        self.mutations.push(mutation);

        Ok(())
    }
}

/// Result of staging one indexed page for deletion in a caller-owned batch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use]
pub struct DeletePage {
    /// Number of committed rows selected for deletion.
    pub staged: usize,
    /// True when no further matching key followed the selected rows at read time.
    pub exhausted: bool,
}

/// A bounded page of rows in live primary-key order.
pub struct Page<E: Entity> {
    /// Typed records from this bounded primary-key traversal.
    pub rows: Vec<E>,
    /// Last returned key, present when another key in this entity follows at read time.
    pub next_after: Option<E::Key>,
}

/// Admitted database owning the supplier's exclusive collection lease.
pub struct Database<M: Memory> {
    map: Map<M>,
    schema: Schema,
    incarnation: [u8; 16],
}

fn initialize_map<M: Memory>(
    memory: RuntimeMemory<M>,
    schema: &Schema,
    manifest: Vec<u8>,
) -> Result<Map<M>, Error> {
    if memory.size() != 0 {
        return Err(Error::Exists);
    }
    let mut map = Map::create(memory);
    map.insert(manifest_key(), manifest);
    for entity in schema.entities() {
        map.insert(
            entity_state_key(entity.id),
            EntityState {
                high_water: entity.auto_increment.then_some(0),
                ..EntityState::default()
            }
            .encode(),
        );
    }

    Ok(map)
}

fn load_manifest<M: Memory>(memory: RuntimeMemory<M>) -> Result<(Map<M>, Vec<u8>), Error> {
    if memory.size() == 0 {
        return Err(Error::Corrupt);
    }
    let map = Map::load(memory);
    let manifest = map.get(&manifest_key()).ok_or(Error::Corrupt)?;
    Ok((map, manifest))
}

impl<M: Memory> Database<M> {
    /// Create in a proven empty governed allocation. Never resets existing data.
    /// # Errors
    /// Refuses an all-zero incarnation or nonempty/unsupported supplier allocation.
    /// # Panics
    /// Supplier failures after initialization starts trap the enclosing IC message.
    pub fn create(
        memory: RuntimeMemory<M>,
        schema: Schema,
        incarnation: [u8; 16],
    ) -> Result<Self, Error> {
        if incarnation == [0; 16] {
            return Err(Error::InvalidSchema);
        }
        let manifest = live_manifest(schema.fingerprint, incarnation);
        let map = initialize_map(memory, &schema, manifest)?;

        Ok(Self {
            map,
            schema,
            incarnation,
        })
    }

    /// Open only an exact manifest/compiled-contract match, without mutation.
    /// This is not a whole-database integrity scan. Entity metadata is checked
    /// when read explicitly or when preparing a write to that entity.
    /// # Errors
    /// Refuses active maintenance, missing/corrupt manifests, foreign contracts or supplier formats.
    /// # Panics
    /// Supplier corruption, including overlong stored keys, traps without repair.
    pub fn open(memory: RuntimeMemory<M>, schema: Schema) -> Result<Self, Error> {
        let (map, manifest) = load_manifest(memory)?;
        if maintenance::admits_gate(&manifest)? {
            return Err(Error::Maintenance);
        }
        if manifest.len() != 56 {
            return Err(Error::Corrupt);
        }
        if &manifest[..8] != MANIFEST_FORMAT.as_bytes() || manifest[8..40] != schema.fingerprint {
            return Err(Error::IncompatibleSchema);
        }
        let incarnation = manifest[40..].try_into().map_err(|_| Error::Corrupt)?;
        if incarnation == [0; 16] {
            return Err(Error::Corrupt);
        }

        Ok(Self {
            map,
            schema,
            incarnation,
        })
    }

    /// Borrow the admitted executable description for inspection.
    #[must_use]
    pub const fn schema(&self) -> &Schema {
        &self.schema
    }

    /// Durable database identity, distinct from schema identity.
    #[must_use]
    pub const fn incarnation(&self) -> [u8; 16] {
        self.incarnation
    }

    /// Read the atomic revision of one admitted entity.
    /// # Errors
    /// Refuses unknown entities and malformed revision metadata.
    pub fn revision<E: Entity>(&self) -> Result<u64, Error> {
        Ok(self.admitted_state(E::SCHEMA)?.revision)
    }

    /// Read the exact maintained whole-entity row count without scanning rows.
    /// This trusts atomic entity metadata; it does not validate row/index integrity.
    /// Filtered counts and row-validating enumeration use the fluent query API.
    /// # Errors
    /// Refuses unadmitted entities and missing or malformed entity metadata.
    /// # Panics
    /// Supplier corruption may trap; this operation never repairs storage.
    pub fn cardinality<E: Entity>(&self) -> Result<u64, Error> {
        Ok(self.admitted_state(E::SCHEMA)?.count)
    }

    #[inline(never)]
    fn admitted_state(&self, proposed: &EntitySchema) -> Result<EntityState, Error> {
        let entity = self.schema.admits(proposed)?;
        read_entity_state(&self.map, entity)
    }

    /// Inspect the maintained whole-entity count by exact admitted schema name.
    /// Like [`Self::cardinality`], this reads metadata without validating rows or indexes.
    /// # Errors
    /// Refuses unknown names and missing or malformed entity metadata.
    /// # Panics
    /// Supplier corruption may trap; this operation never repairs storage.
    pub fn cardinality_by_name(&self, name: &str) -> Result<u64, Error> {
        let entity = self
            .schema
            .entity_by_name(name)
            .ok_or(Error::UnknownEntity)?;

        Ok(read_entity_state(&self.map, entity)?.count)
    }

    /// Read a typed primary key without planning a scan.
    /// # Errors
    /// Refuses unadmitted types or malformed rows.
    #[inline]
    pub fn get<E: Entity>(&self, key: impl Into<crate::Id<E>>) -> Result<Option<E>, Error> {
        let entity = self.schema.admits(E::SCHEMA)?;

        self.get_typed::<E>(entity, key.into().key())
    }

    /// Read the owner of a complete generated unique key, or `None` on a miss.
    /// # Errors
    /// Propagates schema, key admission and row integrity errors.
    pub fn get_unique<K: UniqueKey>(&self, key: &K) -> Result<Option<K::Entity>, Error> {
        let components = key.components();
        let values = components.as_ref();
        if !K::Entity::SCHEMA
            .index_by_name(K::INDEX)
            .is_some_and(|index| index.is_unique_lookup(values.len()))
        {
            return Err(Error::InvalidQuery);
        }

        self.query::<K::Entity>()
            .using_index(K::INDEX, values)
            .work_limit(1)
            .try_one()
    }

    // Share grouping and storage reads across raw/branded keys and result shapes.
    #[inline(never)]
    fn get_many_typed<K: PrimaryKey, R>(
        &self,
        entity: &EntitySchema,
        keys: &[K],
        decode: impl Fn(&EntitySchema, K, &[u8]) -> Result<R, Error>,
    ) -> Result<Vec<Option<R>>, Error> {
        let mut rows: Vec<_> = (0..keys.len()).map(|_| None).collect();
        let Some((&first, rest)) = keys.split_first() else {
            return Ok(rows);
        };
        if rest.iter().all(|&key| key == first) {
            if let Some(bytes) = self.map.get(&row_key(entity.id, first.into_row_key())) {
                for slot in &mut rows {
                    *slot = Some(decode(entity, first, &bytes)?);
                }
            }
            return Ok(rows);
        }

        let mut probes = keys
            .iter()
            .map(|key| row_key(entity.id, key.into_row_key()));
        self.visit_bulk_rows(&mut probes, &mut |slot, bytes| {
            rows[slot] = Some(decode(entity, keys[slot], bytes)?);
            Ok(())
        })?;
        Ok(rows)
    }

    // Share routing and positional bookkeeping across entity and projection types.
    fn visit_bulk_rows(
        &self,
        keys: &mut dyn ExactSizeIterator<Item = StoreKey>,
        visit: &mut BulkRowVisitor<'_>,
    ) -> Result<(), Error> {
        let mut ordered: Vec<_> = keys.enumerate().collect();
        ordered.sort_unstable_by(|left, right| left.1.cmp(&right.1));

        let mut probes = Vec::with_capacity(ordered.len());
        let mut slots = Vec::with_capacity(ordered.len());
        for (slot, key) in ordered {
            if probes.last() != Some(&key) {
                probes.push(key);
            }
            slots.push((probes.len() - 1, slot));
        }

        let mut groups = slots.chunk_by(|left, right| left.0 == right.0);
        self.map.try_visit_sorted_keys(&probes, |_, bytes| {
            let group = groups.next().expect("one visit per distinct key");
            if let Some(bytes) = bytes {
                for &(_, slot) in group {
                    visit(slot, &bytes)?;
                }
            }
            Ok(())
        })
    }

    // Keep traversal separate from the static type's admission call. Passing
    // its admitted descriptor lets compatible typed readers share machine code.
    #[inline(never)]
    fn get_typed<E: Entity>(&self, entity: &EntitySchema, key: E::Key) -> Result<Option<E>, Error> {
        self.map
            .get(&row_key(entity.id, key.into_row_key()))
            .map(|bytes| decode_primary::<E>(&bytes, key))
            .transpose()
    }

    /// Read at most 32 rows in primary-key order; continuation is live, not a snapshot.
    /// # Errors
    /// Refuses zero/oversized limits, unadmitted types or corrupt rows.
    /// # Panics
    /// Supplier corruption, including overlong stored keys, traps without repair.
    #[inline]
    pub fn page<E: Entity>(&self, after: Option<E::Key>, limit: usize) -> Result<Page<E>, Error> {
        let entity = self.schema.admits(E::SCHEMA)?;

        self.page_typed::<E>(entity, after, limit)
    }

    #[inline(never)]
    fn page_typed<E: Entity>(
        &self,
        entity: &EntitySchema,
        after: Option<E::Key>,
        limit: usize,
    ) -> Result<Page<E>, Error> {
        if !(1..=MAX_PAGE_ROWS).contains(&limit) {
            return Err(Error::Limit);
        }
        let prefix = prefix(ROW_TAG, entity.id, &[]);
        let lower = match after {
            Some(key) => std::ops::Bound::Excluded(row_key(entity.id, key.into_row_key())),
            None => std::ops::Bound::Included(
                StoreKey::new(prefix.clone()).expect("row namespace fits"),
            ),
        };
        let mut entries = self.map.range((lower, std::ops::Bound::Unbounded));
        let mut rows = Vec::new();
        let mut last = None;
        for _ in 0..limit {
            let Some((id, bytes)) = next_primary(&mut entries, &prefix, entity)? else {
                break;
            };
            let id = E::Key::from_row_key(id)?;
            rows.push(decode_primary::<E>(&bytes, id)?);
            last = Some(id);
        }

        // Look ahead only on a full page. The next row is decoded on its own page.
        let more = more_in_prefix(&mut entries, &prefix, rows.len(), limit);
        Ok(Page {
            next_after: if more { last } else { None },
            rows,
        })
    }

    /// Read the first bounded collection under an exact, nonempty leading index prefix.
    /// Exact operands obey field bounds and the 512-byte complete-key budget.
    /// Use `IndexValue::Absent` for an absent optional component. A present-only
    /// unique index refuses absent operands because it does not enumerate those rows.
    /// Reading a named Boolean-filtered index returns only its members.
    /// # Errors
    /// Refuses unknown indexes, mismatched operand types, invalid prefix/limit or
    /// inconsistent index entries. This method does not yet return continuation.
    #[inline]
    pub fn index_prefix<E: Entity>(
        &self,
        index: &str,
        values: &[IndexValue<'_>],
        limit: usize,
    ) -> Result<Vec<E>, Error> {
        let entity = self.schema.admits(E::SCHEMA)?;

        self.index_prefix_typed::<E>(entity, index, values, limit)
    }

    #[inline(never)]
    fn index_prefix_typed<E: Entity>(
        &self,
        entity: &EntitySchema,
        index: &str,
        values: &[IndexValue<'_>],
        limit: usize,
    ) -> Result<Vec<E>, Error> {
        let prefix = index_prefix_key(entity, index, values, limit)?;
        let mut rows = Vec::new();
        let mut entries = self.map.range(prefix.clone()..);
        for _ in 0..limit {
            let Some(entry) = next_index(&self.map, &mut entries, &prefix, entity)? else {
                break;
            };
            let row = E::decode(&entry.bytes)?;
            let info = row.__row_info();
            visit_index_components(entity, &info, |idx, components| {
                check_component_framing(entity, idx, components)
            })?;
            validate_index_entry(entity, &info, entry.owner, &entry.index_key)?;
            rows.push(row);
        }

        Ok(rows)
    }

    /// Stage up to `limit` deletes for rows whose indexed field equals `value`.
    /// Choose 1 through [`Batch::MAX_MUTATIONS`], leaving space for other writes.
    /// The read sees committed state. Commit each page before requesting the next.
    /// A full page uses one key lookahead to determine exhaustion.
    /// # Errors
    /// Requires a primary key or complete secondary index beginning with `field`. Invalid operands,
    /// corrupt rows or indexes, and insufficient batch capacity leave the batch untouched.
    pub fn stage_delete_page<'a, E: Entity>(
        &self,
        batch: &mut Batch,
        field: &str,
        value: impl Into<IndexValue<'a>>,
        limit: usize,
    ) -> Result<DeletePage, Error> {
        self.stage_prefix_deletes(
            batch,
            self.schema.admits(E::SCHEMA)?,
            field,
            value.into(),
            limit,
        )
    }

    #[inline(never)]
    fn stage_prefix_deletes(
        &self,
        batch: &mut Batch,
        entity: &'static EntitySchema,
        field: &str,
        value: IndexValue<'_>,
        limit: usize,
    ) -> Result<DeletePage, Error> {
        if !(1..=Batch::MAX_MUTATIONS).contains(&limit) {
            return Err(Error::Limit);
        }
        let primary = entity.primary_key.first() == Some(&field);
        let prefix = if primary {
            value.admit(
                entity
                    .field_by_name(field)
                    .ok_or(Error::InvalidSchema)?
                    .value,
                false,
            )?;
            let mut bytes = prefix(ROW_TAG, entity.id, &[]);
            value.append_component(false, &mut bytes);
            bytes
        } else {
            let index = entity
                .indexes
                .iter()
                .filter(|index| index.fields.first() == Some(&field) && index.covers_all_rows())
                .min_by_key(|index| index.fields.len())
                .ok_or(Error::InvalidQuery)?;
            admit_index_prefix(entity, index, &[value])?
        };
        let prefix = StoreKey::new(prefix)?;
        let mut entries = self.map.range(prefix.clone()..);
        let mut keys = Vec::new();
        while keys.len() < limit {
            let owner = if primary {
                let Some((owner, bytes)) = next_primary(&mut entries, &prefix, entity)? else {
                    break;
                };
                if entity.inspect_row(&bytes)?.key != owner {
                    return Err(Error::Corrupt);
                }
                owner
            } else {
                let Some(entry) = next_index(&self.map, &mut entries, &prefix, entity)? else {
                    break;
                };
                validate_index_entry(
                    entity,
                    &entity.inspect_row(&entry.bytes)?,
                    entry.owner,
                    &entry.index_key,
                )?;
                entry.owner
            };
            keys.push(owner);
        }
        let staged = keys.len();
        if staged > batch.remaining_mutations() {
            return Err(Error::Limit);
        }
        let exhausted = !more_in_prefix(&mut entries, &prefix, staged, limit);
        batch.mutations.extend(keys.into_iter().map(|key| Mutation {
            entity,
            kind: Kind::Delete(key),
        }));
        Ok(DeletePage { staged, exhausted })
    }

    /// Prepare final state, then synchronously apply rows, indexes, revisions and counts.
    /// A normal refusal occurs before persistent writes. Success is not a separate
    /// durability point from the surrounding IC message. Empty/no-op batches preserve revisions.
    /// # Errors
    /// Refuses missing/existing rows, duplicate targets, uniqueness/reference violations,
    /// corruption or limits. References use the intended final batch state.
    /// # Panics
    /// Supplier failures after the first mutation trap; never catch and continue an IC commit.
    pub fn commit(&mut self, batch: Batch) -> Result<(), Error> {
        observe!(commit, {
            let pending = self.stage_batch(batch, None)?;
            self.commit_staged(pending, None).map(|_| ())
        })
    }

    /// Insert or replace one row by primary key and return its stored value.
    /// # Errors
    /// Propagates batch preparation and commit errors, including unique conflicts.
    /// # Panics
    /// Supplier failures during publication trap as in [`Self::commit`].
    pub fn upsert<E: Entity>(&mut self, row: &E) -> Result<E, Error> {
        let mut batch = Batch::new();
        batch.upsert(row)?;
        self.commit_returning(batch, row.id())
    }

    /// Commit the whole batch and return the selected insert or replacement,
    /// including its final managed timestamps. The row is decoded during preparation.
    /// # Errors
    /// Returns [`Error::Missing`] if the batch has no insert or replacement for
    /// this entity and key. All ordinary [`Self::commit`] refusals apply.
    /// # Panics
    /// Supplier failures during publication trap as in [`Self::commit`].
    pub fn commit_returning<E: Entity>(
        &mut self,
        batch: Batch,
        key: impl Into<crate::Id<E>>,
    ) -> Result<E, Error> {
        observe!(commit, {
            self.schema.admits(E::SCHEMA)?;
            let mut row = None;
            let selected = ReturningRow {
                entity: E::SCHEMA.id,
                key: &key.into().key().into_row_key(),
                decode: &mut |bytes| {
                    row = Some(E::decode(bytes)?);
                    Ok(())
                },
            };
            let pending = self.stage_batch(batch, Some(selected))?;
            let row = row.ok_or(Error::Missing)?;
            self.commit_staged(pending, None)?;

            Ok(row)
        })
    }

    /// Stage a typed insert in a detached batch, resolving integer identities from this store.
    /// The returned key can be referenced by other mutations in the same batch.
    /// # Errors
    /// Refuses invalid input or an exhausted sequence. If another batch commits the
    /// same allocation first, rebuild the stale batch after its commit is refused.
    pub fn stage_insert<I: crate::InsertInput>(
        &self,
        batch: &mut Batch,
        input: I,
    ) -> Result<I::Entity, Error> {
        let entity = I::Entity::SCHEMA;
        if !entity.auto_increment {
            return batch.insert_input(input);
        }
        let previous = batch.mutations.iter().rev().find(|m| {
            m.entity.id == entity.id && matches!(m.kind, Kind::Put(WriteMode::Issued, ..))
        });
        let last = if let Some(mutation) = previous {
            numeric_identity(mutation.key())?
        } else {
            self.admitted_state(entity)?
                .high_water
                .ok_or(Error::Corrupt)?
        };
        batch.materialize(
            input,
            Some(last.checked_add(1).ok_or(Error::ArithmeticOverflow)?),
        )
    }

    pub(crate) fn insert_if_absent<K: UniqueKey>(
        &mut self,
        input: impl crate::InsertInput<Entity = K::Entity>,
    ) -> Result<crate::InsertOutcome<K::Entity>, Error> {
        let entity = K::Entity::SCHEMA;
        let index = entity
            .index_by_name(K::INDEX)
            .filter(|i| i.unique)
            .ok_or(Error::InvalidQuery)?;
        let mut batch = Batch::new();
        let row = self.stage_insert(&mut batch, input)?;
        let prefix = index_prefix(entity.id, index.id);
        let applied = observe!(commit, {
            let pending = self.stage_batch(batch, None)?;
            self.commit_staged(
                pending,
                Some(ConflictTarget {
                    entity,
                    prefix: &prefix,
                }),
            )
        })?;
        Ok(if applied {
            crate::InsertOutcome::Inserted(row)
        } else {
            crate::InsertOutcome::AlreadyPresent
        })
    }

    // False means the single conditional insert was validated and skipped.
    fn commit_staged(
        &mut self,
        pending: BatchPreparation,
        conflict: Option<ConflictTarget<'_>>,
    ) -> Result<bool, Error> {
        let Some(prepared) = self.prepare_batch(pending, conflict)? else {
            return Ok(false);
        };
        self.apply_batch(prepared);
        Ok(true)
    }

    // Supplier failures during stable writes trap and roll back the IC message.
    fn apply_batch(&mut self, prepared: PreparedBatch) {
        let PreparedBatch { removes, writes } = prepared;
        remove_prepared(&mut self.map, removes);
        for (key, value) in writes {
            self.map.insert(key, value);
        }
    }

    fn stage_batch(
        &self,
        batch: Batch,
        mut selected: Option<ReturningRow<'_>>,
    ) -> Result<BatchPreparation, Error> {
        let mut pending = BatchPreparation::default();
        let mut index_runs = DeleteIndexRuns {
            direction: None,
            slots: Vec::new(),
        };
        for mutation in batch.mutations {
            pending.stage(
                self,
                mutation,
                batch.operation_time,
                selected.as_mut(),
                &mut index_runs,
            )?;
        }
        Ok(pending)
    }

    fn prepare_batch(
        &self,
        pending: BatchPreparation,
        conflict: Option<ConflictTarget<'_>>,
    ) -> Result<Option<PreparedBatch>, Error> {
        let BatchPreparation {
            removes,
            mut writes,
            unique,
            entities,
            required,
            deleted,
            ..
        } = pending;
        if let UniqueDecision::AlreadyPresent =
            self.check_unique_keys(unique, &removes, conflict)?
        {
            // No candidate row will be published to satisfy its own references.
            self.validate_required_targets(&required, &removes, &BTreeMap::new())?;
            return Ok(None);
        }
        self.validate_required_targets(&required, &removes, &writes)?;
        self.validate_deleted_targets(&deleted, &removes)?;
        for (entity, pending) in entities {
            if let Some(state) = pending.finish()? {
                writes.insert(entity_state_key(entity), state.encode());
            }
        }
        Ok(Some(PreparedBatch { removes, writes }))
    }

    fn check_unique_keys(
        &self,
        unique: BTreeSet<StoreKey>,
        removes: &BTreeSet<StoreKey>,
        conflict: Option<ConflictTarget<'_>>,
    ) -> Result<UniqueDecision, Error> {
        // Check existing owners only after all releases in this batch are known.
        let mut decision = UniqueDecision::Apply;
        for key in unique {
            if let Some(ConflictTarget { entity, prefix }) = conflict
                && key.starts_with(prefix)
            {
                if let Some(encoded) = self.map.get(&key) {
                    validate_index_owner(&self.map, entity, &key, &encoded)?;
                    decision = UniqueDecision::AlreadyPresent;
                }
                continue;
            }
            if self.map.contains_key(&key) && !removes.contains(&key) {
                return Err(Error::UniqueViolation);
            }
        }
        Ok(decision)
    }

    // Reuse the prepared final rows and ordinary index changes. No durable
    // relationship catalog or second mutation executor is involved.
    fn validate_required_targets(
        &self,
        required: &BTreeSet<(u32, RowKey)>,
        removes: &BTreeSet<StoreKey>,
        writes: &BTreeMap<StoreKey, Vec<u8>>,
    ) -> Result<(), Error> {
        for &(entity, id) in required {
            let key = row_key(entity, id);
            if writes.contains_key(&key) {
                continue;
            } // prepared, validated final target
            if removes.contains(&key) {
                return Err(Error::ReferenceViolation);
            }
            validate_reference_target(&self.map, &self.schema, entity, id)?;
        }
        Ok(())
    }

    fn validate_deleted_targets(
        &self,
        deleted: &[(u32, RowKey)],
        removes: &BTreeSet<StoreKey>,
    ) -> Result<(), Error> {
        // A lower-bound seek proves the gap before its first physical key is empty.
        // Keep one such gap only for this immutable preparation pass.
        let mut gap = None;
        for &(target, id) in deleted {
            for entity in self.schema.entities() {
                let scalar = entity.fields.iter().filter_map(|field| {
                    let reference = field.reference.filter(|value| value.entity == target)?;
                    Some(match reference.index {
                        Some(index) => reference_prefix(entity, field, index, id)
                            .and_then(StoreKey::new)
                            .map(ReverseLookup::Secondary),
                        None => {
                            let key = row_key(entity.id, id);
                            Ok(if entity.primary_key.len() == 1 {
                                ReverseLookup::Exact(key)
                            } else {
                                ReverseLookup::PrimaryPrefix(key)
                            })
                        }
                    })
                });
                let composite = entity
                    .indexes
                    .iter()
                    .filter(|index| {
                        index
                            .reference
                            .is_some_and(|name| crate::__private::handle(name) == target)
                    })
                    .map(|index| {
                        let mut prefix = index_prefix(entity.id, index.id);
                        id.append_to(&mut prefix);
                        StoreKey::new(prefix).map(ReverseLookup::Secondary)
                    });
                for path in scalar.chain(composite) {
                    path?.validate(&self.map, entity, id, removes, &mut gap, deleted.len() > 1)?;
                }
            }
        }

        Ok(())
    }
}

struct EmptyGap {
    start: StoreKey,
    next_key: Option<StoreKey>,
}

impl EmptyGap {
    fn covers_prefix(&self, prefix: &StoreKey) -> bool {
        &self.start <= prefix
            && self
                .next_key
                .as_ref()
                .is_none_or(|key| key > prefix && !key.starts_with(prefix))
    }
}

enum ReverseLookup {
    Exact(StoreKey),
    PrimaryPrefix(StoreKey),
    Secondary(StoreKey),
}

impl ReverseLookup {
    fn validate<M: Memory>(
        &self,
        map: &Map<M>,
        entity: &EntitySchema,
        id: RowKey,
        removes: &BTreeSet<StoreKey>,
        gap: &mut Option<EmptyGap>,
        remember_gap: bool,
    ) -> Result<(), Error> {
        let prefix = match self {
            Self::Exact(key) => {
                if !removes.contains(key)
                    && let Some(bytes) = map.get(key)
                {
                    if entity.inspect_row(&bytes)?.key != id {
                        return Err(Error::Corrupt);
                    }
                    return Err(Error::ReferenceViolation);
                }
                return Ok(());
            }
            Self::PrimaryPrefix(prefix) | Self::Secondary(prefix) => prefix,
        };
        if gap.as_ref().is_some_and(|gap| gap.covers_prefix(prefix)) {
            return Ok(());
        }
        // Each skipped entry belongs to a distinct changed row in
        // this range. At most one batch of skips plus one survivor.
        let mut entries = map.range(prefix.clone()..);
        for position in 0..=Batch::MAX_MUTATIONS {
            let entry = match entries.next() {
                Some(entry) if entry.key().starts_with(prefix) => entry,
                boundary => {
                    if position == 0 && remember_gap {
                        *gap = Some(EmptyGap {
                            start: prefix.clone(),
                            next_key: boundary.map(|entry| entry.key().clone()),
                        });
                    }
                    break;
                }
            };
            if removes.contains(entry.key()) {
                if position == Batch::MAX_MUTATIONS {
                    return Err(Error::Corrupt);
                }
                continue;
            }
            if matches!(self, Self::PrimaryPrefix(_)) {
                let owner = entity.decode_key(&entry.key()[ENTITY_PREFIX_BYTES..])?;
                if entity.inspect_row(&entry.value())?.key != owner {
                    return Err(Error::Corrupt);
                }
            } else {
                validate_index_owner(map, entity, entry.key(), &entry.value())?;
            }

            return Err(Error::ReferenceViolation);
        }
        Ok(())
    }
}

fn reference_prefix(
    entity: &EntitySchema,
    field: &crate::FieldSchema,
    index: u32,
    target: RowKey,
) -> Result<Vec<u8>, Error> {
    if matches!(field.value, FieldType::List { .. }) {
        return Ok(list_target_prefix(entity.id, index, target));
    }
    let optional = if matches!(field.value, FieldType::Named(_)) {
        let index = entity
            .indexes
            .iter()
            .find(|entry| entry.id == index)
            .ok_or(Error::Corrupt)?;
        entity.reference_source(field, index)?.optional
    } else {
        field.optional
    };
    let mut prefix = index_prefix(entity.id, index);
    if optional {
        prefix.push(1);
    }
    target.append_to(&mut prefix);
    Ok(prefix)
}

fn remove_prepared<M: Memory>(map: &mut Map<M>, removes: BTreeSet<StoreKey>) {
    let expected = removes.len() as u64;
    assert_eq!(
        map.remove_many(removes),
        expected,
        "prepared removal set changed"
    );
}

fn reconcile_indexes<'a, M: Memory>(
    map: &'a Map<M>,
    mutation: &Mutation,
    old: &[u8],
    after_indexes: &mut Vec<IndexEntry>,
    removes: &mut BTreeSet<StoreKey>,
    index_runs: &mut DeleteIndexRuns<'a, M>,
) -> Result<(), Error> {
    let info = mutation.entity.inspect_row(old)?;
    if info.key != mutation.key() {
        return Err(Error::Corrupt);
    }
    let owner = info.key.encode();
    for (slot, IndexEntry { key, .. }) in index_entries(mutation.entity, &info)?
        .into_iter()
        .enumerate()
    {
        let value = index_runs.read(map, slot, &key);
        if value.as_deref() != Some(owner.as_slice()) {
            return Err(Error::Corrupt);
        }

        // Same physical key and owner: leave the verified entry in place.
        // Its unique value remains occupied during final-state admission.
        if let Some(position) = after_indexes.iter().position(|after| after.key == key) {
            after_indexes.remove(position);
        } else {
            removes.insert(key);
        }
    }
    Ok(())
}

// Probe at most one neighboring entry per expected secondary key. A gap or different order
// switches that slot to point reads for the rest of the same-entity delete run.
// Every successful probe checks the full key; the caller checks its stored owner.
struct DeleteIndexRuns<'a, M: Memory> {
    direction: Option<bool>,
    slots: Vec<Option<MapIter<'a, StoreKey, Vec<u8>, M>>>,
}

impl<'a, M: Memory> DeleteIndexRuns<'a, M> {
    fn begin(&mut self, mutation: &Mutation, previous: Option<&(u32, RowKey)>) {
        self.direction = previous.and_then(|&(entity, key)| {
            (entity == mutation.entity.id && matches!(mutation.kind, Kind::Delete(_)))
                .then(|| mutation.key() < key)
        });
        if self.direction.is_none() {
            self.slots.clear();
        }
    }
    fn read(&mut self, map: &'a Map<M>, slot: usize, key: &StoreKey) -> Option<Vec<u8>> {
        let Some(descending) = self.direction.filter(|_| key.first() == Some(&INDEX_TAG)) else {
            return map.get(key);
        };
        let runs = &mut self.slots;
        if slot == runs.len() {
            let entries = if descending {
                map.range(..=key.clone())
            } else {
                map.range(key.clone()..)
            };
            runs.push(Some(entries));
        }
        let run = &mut runs[slot];
        if let Some(entry) = run.as_mut().and_then(|entries| {
            if descending {
                entries.next_back()
            } else {
                entries.next()
            }
        }) && entry.key() == key
        {
            return Some(entry.value());
        }
        *run = None;
        map.get(key)
    }
}

// Physical key headers contain a namespace tag and fixed-width schema handles.
const ENTITY_STATE_TAG: u8 = 1;
const ROW_TAG: u8 = 2;
const INDEX_TAG: u8 = 3;
const LIST_LINK_TAG: u8 = 4;

const ENTITY_PREFIX_BYTES: usize = 1 + size_of::<u32>();
const INDEX_PREFIX_BYTES: usize = ENTITY_PREFIX_BYTES + size_of::<u32>();

fn prefix(tag: u8, entity: u32, suffix: &[u8]) -> Vec<u8> {
    let mut key = Vec::with_capacity(ENTITY_PREFIX_BYTES + suffix.len());
    key.push(tag);
    key.extend_from_slice(&entity.to_be_bytes());
    key.extend_from_slice(suffix);

    key
}

fn entity_state_key(entity: u32) -> StoreKey {
    StoreKey::new(prefix(ENTITY_STATE_TAG, entity, &[])).expect("entity state key fits")
}

fn read_revision<M: Memory>(map: &Map<M>, entity: &EntitySchema) -> Result<u64, Error> {
    Ok(read_entity_state(map, entity)?.revision)
}

struct PendingEntityState {
    state: EntityState,
    changed: bool,
    delta: i64,
}

impl PendingEntityState {
    fn admit_identity(&mut self, mutation: &Mutation) -> Result<(), Error> {
        if let Some(high) = &mut self.state.high_water {
            let id = numeric_identity(mutation.key())?;
            match &mutation.kind {
                Kind::Put(WriteMode::Issued, ..) => {
                    if high.checked_add(1) != Some(id) {
                        return Err(Error::Exists);
                    }
                    *high = id;
                }
                Kind::Put(WriteMode::Insert, ..) => return Err(Error::ManagedField),
                _ if id == 0 || id > *high => return Err(Error::Corrupt),
                _ => {}
            }
        }
        Ok(())
    }

    fn finish(self) -> Result<Option<EntityState>, Error> {
        if !self.changed {
            return Ok(None);
        }
        let mut state = self.state;
        state.revision = state.revision.checked_add(1).ok_or(Error::Limit)?;
        state.count = if self.delta >= 0 {
            state
                .count
                .checked_add(self.delta as u64)
                .ok_or(Error::Limit)?
        } else {
            state
                .count
                .checked_sub(self.delta.unsigned_abs())
                .ok_or(Error::Corrupt)?
        };
        Ok(Some(state))
    }
}

/// Atomic entity metadata read directly from storage during ordinary open.
#[derive(Default)]
struct EntityState {
    revision: u64,
    count: u64,
    high_water: Option<u64>,
}
impl EntityState {
    fn encode(&self) -> Vec<u8> {
        let mut bytes = self.revision.to_le_bytes().to_vec();
        bytes.extend(self.count.to_le_bytes());
        if let Some(high) = self.high_water {
            bytes.extend(high.to_le_bytes());
        }

        bytes
    }
}
fn numeric_identity(key: RowKey) -> Result<u64, Error> {
    match key {
        RowKey::Single(crate::primary::KeyComponent::Nat32(id)) => Ok(u64::from(id)),
        RowKey::Single(crate::primary::KeyComponent::Nat64(id)) => Ok(id),
        _ => Err(Error::InvalidSchema),
    }
}
fn read_entity_state<M: Memory>(map: &Map<M>, entity: &EntitySchema) -> Result<EntityState, Error> {
    let bytes = map
        .get(&entity_state_key(entity.id))
        .ok_or(Error::Corrupt)?;
    let (revision, count) = bytes.split_first_chunk::<8>().ok_or(Error::Corrupt)?;
    let revision = u64::from_le_bytes(*revision);
    let (count, tail) = count.split_first_chunk::<8>().ok_or(Error::Corrupt)?;
    let count = u64::from_le_bytes(*count);
    let high_water = if entity.auto_increment {
        let high = u64::from_le_bytes(tail.try_into().map_err(|_| Error::Corrupt)?);
        if high < count
            || (entity.leading_key_type()? == FieldType::Nat32 && high > u64::from(u32::MAX))
        {
            return Err(Error::Corrupt);
        }
        Some(high)
    } else {
        if !tail.is_empty() {
            return Err(Error::Corrupt);
        }
        None
    };
    // The first insertion advances the revision in the same batch.
    if revision == 0 && count != 0 {
        return Err(Error::Corrupt);
    }

    Ok(EntityState {
        revision,
        count,
        high_water,
    })
}

fn row_key(entity: u32, id: RowKey) -> StoreKey {
    let mut key = prefix(ROW_TAG, entity, &[]);
    id.append_to(&mut key);

    StoreKey::new(key).expect("bounded primary key fits")
}

fn index_prefix(entity: u32, index: u32) -> Vec<u8> {
    prefix(INDEX_TAG, entity, &index.to_be_bytes())
}
// One entry per distinct target of a list field, suffixed by its owner key.
fn list_target_prefix(entity: u32, field: u32, target: RowKey) -> Vec<u8> {
    let mut key = prefix(LIST_LINK_TAG, entity, &field.to_be_bytes());
    target.append_to(&mut key);
    key
}

// Direct lookups and fluent reads share exact prefix admission and completion bounds.
fn admit_index_prefix(
    entity: &EntitySchema,
    index: &crate::IndexSchema,
    values: &[IndexValue<'_>],
) -> Result<Vec<u8>, Error> {
    if values.len() > index.fields.len() {
        return Err(Error::Limit);
    }
    let mut prefix = index_prefix(entity.id, index.id);
    for (value, name) in values.iter().zip(index.fields) {
        let field = entity.index_field(name).ok_or(Error::InvalidSchema)?;
        value.admit(field.value, field.optional)?;
        if index.present_only && *value == IndexValue::Absent {
            return Err(Error::InvalidOperand);
        }
        value.append_component(field.optional, &mut prefix);
        if prefix.len() > crate::MAX_INDEX_KEY_BYTES {
            return Err(Error::Limit);
        }
    }
    let mut completion = if index.unique {
        0
    } else {
        entity.primary_key.iter().try_fold(0, |sum, name| {
            Ok::<_, Error>(
                sum + key::minimum_bytes(entity.field_by_name(name).ok_or(Error::Corrupt)?.value)?,
            )
        })?
    };
    for name in &index.fields[values.len()..] {
        let field = entity.index_field(name).ok_or(Error::InvalidSchema)?;
        completion += if field.optional && !index.present_only {
            1
        } else {
            key::minimum_bytes(field.value)? + usize::from(field.optional)
        };
    }
    if prefix.len() + completion > crate::MAX_INDEX_KEY_BYTES {
        return Err(Error::Limit);
    }

    Ok(prefix)
}
// RowInfo may come from a generated entity or the shared stored-row decoder.
fn visit_index_components(
    entity: &EntitySchema,
    info: &RowInfo,
    mut visit: impl FnMut(&crate::IndexSchema, &[u8]) -> Result<(), Error>,
) -> Result<(), Error> {
    if info.indexes.len() != entity.indexes.len() {
        return Err(Error::Corrupt);
    }
    for (index, values) in entity.indexes.iter().zip(&info.indexes) {
        let Some(values) = values else {
            if !index.covers_all_rows() {
                continue;
            }

            return Err(Error::Corrupt);
        };
        visit(index, values)?;
    }

    Ok(())
}

// Generated RowInfo can be supplied by an Entity implementation. Check its
// component bytes before admitting them as physical index keys.
fn check_component_framing(
    entity: &EntitySchema,
    index: &crate::IndexSchema,
    mut remaining: &[u8],
) -> Result<(), Error> {
    for name in index.fields {
        let field = entity.index_field(name).ok_or(Error::Corrupt)?;
        key::consume_component(&mut remaining, field, index.present_only, Error::Corrupt)?;
    }
    if !remaining.is_empty() {
        return Err(Error::Corrupt);
    }

    Ok(())
}

struct IndexEntry {
    key: StoreKey,
    unique: bool,
}

fn index_entries(entity: &EntitySchema, info: &RowInfo) -> Result<Vec<IndexEntry>, Error> {
    let mut entries = Vec::new();
    visit_index_components(entity, info, |index, values| {
        check_component_framing(entity, index, values)?;
        let mut key = index_prefix(entity.id, index.id);
        key.extend_from_slice(values);
        if !index.unique {
            info.key.append_to(&mut key);
        }
        entries.push(IndexEntry {
            key: StoreKey::new(key)?,
            unique: index.unique,
        });

        Ok(())
    })?;

    let mut links = BTreeSet::new();
    for &(field, target) in &info.list_links {
        if links.insert((field, target)) {
            let mut key = list_target_prefix(entity.id, field, target);
            info.key.append_to(&mut key);
            entries.push(IndexEntry {
                key: StoreKey::new(key)?,
                unique: false,
            });
        }
    }
    Ok(entries)
}

// A visited entry must agree with its owner in namespace, components and suffix.
// Stored-row inspection has decoded the typed components and encoded them with
// the canonical key writer. Generated RowInfo callers must check framing first.
// All indexes still obey the physical size limit, including unrelated entries.
fn validate_index_entry(
    entity: &EntitySchema,
    info: &RowInfo,
    owner: RowKey,
    key: &[u8],
) -> Result<(), Error> {
    if info.key != owner {
        return Err(Error::Corrupt);
    }
    let (header, payload) = key
        .split_at_checked(INDEX_PREFIX_BYTES)
        .ok_or(Error::Corrupt)?;
    if header[1..ENTITY_PREFIX_BYTES] != entity.id.to_be_bytes() {
        return Err(Error::Corrupt);
    }
    let id = u32::from_be_bytes(
        header[ENTITY_PREFIX_BYTES..]
            .try_into()
            .map_err(|_| Error::Corrupt)?,
    );
    let owner = owner.encode();
    let matches = match header[0] {
        INDEX_TAG => {
            let mut found = false;
            visit_index_components(entity, info, |index, values| {
                let suffix = index_suffix(index, values, &owner)?;
                if index.id == id {
                    found = payload.strip_prefix(values) == Some(suffix);
                }
                Ok(())
            })?;
            found
        }
        LIST_LINK_TAG => {
            visit_index_components(entity, info, |index, values| {
                check_component_framing(entity, index, values)?;
                index_suffix(index, values, &owner)?;
                Ok(())
            })?;
            list_link_matches(entity, info, id, &owner, payload)?
        }
        _ => return Err(Error::Corrupt),
    };
    if matches { Ok(()) } else { Err(Error::Corrupt) }
}

fn index_suffix<'a>(
    index: &crate::IndexSchema,
    values: &[u8],
    owner: &'a [u8],
) -> Result<&'a [u8], Error> {
    let suffix = if index.unique { &[] } else { owner };
    if INDEX_PREFIX_BYTES + values.len() + suffix.len() > crate::MAX_INDEX_KEY_BYTES {
        return Err(Error::Limit);
    }
    Ok(suffix)
}

fn list_link_matches(
    entity: &EntitySchema,
    info: &RowInfo,
    index: u32,
    owner: &[u8],
    payload: &[u8],
) -> Result<bool, Error> {
    let item = entity
        .fields
        .iter()
        .find_map(|field| match (field.reference, field.value) {
            (Some(reference), FieldType::List { item, .. }) if reference.index == Some(index) => {
                Some(*item)
            }
            _ => None,
        })
        .ok_or(Error::Corrupt)?;
    // Both components are bounded primary keys. Decode the target once even
    // if the owner repeats a reference in its list.
    let target = RowKey::decode(payload.strip_suffix(owner).ok_or(Error::Corrupt)?, item)?;
    Ok(info.list_links.contains(&(index, target)))
}
