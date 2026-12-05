# IC DB Explorer changelog

## [0.7.10] - Unreleased

### 🔄 Changed

- The data browser resolves displayed fields and compound reference paths once per page.
- The records view and data browser share millisecond timestamp formatting, including the fallback for dates outside the browser’s supported range.

## [0.7.9] - 2026-12-05

### 🔄 Changed

- Stored records, hosted data and related documents use one set of page controls. Each view keeps its own cursor history and labels.
- The local data browser shows the HTTP status text when a failed browse request returns an empty body.

## [0.7.8] - 2026-12-04

### 🔄 Changed

- Store views use the page reader and reference targets supplied by their source. Entity, related-record and hosted pages share request cancellation when the selection changes.

## [0.7.7] - 2026-12-04

### 🔄 Changed

- Explorer uses the same pagination history for entity rows, related records and hosted data. Local fixture and compiled-schema responses supply a common fingerprint to the data view.

### 🐛 Fixed

- Exact subaccount lookups in the fixture require 64 hexadecimal digits and accept either case.

## [0.7.6] - 2026-12-04

### 🐛 Fixed

- Schema and Data links resolve weak references against the selected canister’s exposed stores, including when the source and target share an entity name.
- Hosted Explorer renders the supplied schema immediately. Local fixture routes now reject malformed hexadecimal cursor text and cursors over the database limit before querying the fixture.

## [0.7.5] - 2026-12-03

### 🔄 Changed

- The schema example, fixture browser and desktop launcher provide Clap help and validate arguments before opening the explorer.

## [0.7.4] - 2026-12-02

### 🔄 Changed

- The private desktop launcher builds in the product workspace and opens the port selected by the fixture server. Schema-browser fixtures now build in the qualification workspace. [#57](https://github.com/dragginzgame/ic-db/issues/57)

## [0.7.3] - 2026-12-02

### 🔄 Changed

- Schema inspection shows the encoded size of zero and nonzero subaccounts, standalone and inside Account.

## [0.7.2] - 2026-12-01

### ✨ Added

- Browse bounded rows in the Data view, follow references and select a canister through a host-supplied transport. The local fixture provides a working adapter. [#51 — browse entity pages](https://github.com/dragginzgame/ic-db/issues/51).

### 🔄 Changed

- The fixture client now prepares Document table pages, including the optional related Entry columns, for the record browser.

## [0.7.1] - 2026-12-01

### 🔄 Changed

- Entity pages show outgoing relations first, followed by a separate **Referenced by** table for incoming references.

## [0.7.0] - 2026-12-01

### ✨ Added

- Weak reference links select the target store and entity. The RPG visit fixture retains live and retired map cell IDs. [#49 Support Explorer navigation for historical IDs](https://github.com/dragginzgame/ic-db/issues/49).

## [0.6.0] - 2026-11-30

### 🔄 Changed

- Stale entity links identify the missing entity and keep the store browser available. Relation navigation uses explicit target names and derives relations once per loaded schema.

## [0.5.1] - 2026-11-30

### ✨ Added

- Group entities by namespace and use qualified names for filtering, selection and relation navigation.

## [0.5.0] - 2026-11-30

### ✨ Added

- Show the primary key and its ordered fields as the lookup path for primary-key-backed references in IC DB 0.47 schemas.

## [0.4.0] - 2026-11-30

### ✨ Added

- Inspect primary-key components in declared order and follow compound reference indexes to their target entity. [#47](https://github.com/dragginzgame/ic-db/issues/47)

- Show the source member path and target for references inside embedded records.
- Show the Boolean membership condition beside filtered indexes in schema inspection.

## [0.3.0] - 2026-11-30

### ✨ Added

- Identify auto-increment integer primary keys in schema field details.

## [0.2.0] - 2026-11-30

### 🔄 Changed

- Schema-owner examples now use IC DB 0.44 store rosters. Entity fields appear in declaration order in the browser and JSON export, followed by generated timestamps.
- Show timestamps as UTC dates and durations in seconds or milliseconds. Schema details identify the stored precision.

### ✨ Added

- Browse incoming and outgoing relations with their lookup indexes. Open the referenced Entry directly from a Document row.
- Reopen a store, entity or supported record lookup by URL and retrace navigation with browser history.

## [0.1.2] - 2026-11-30

### ✨ Added

- Open a schema-only browser or export JSON from compiled canister store rosters. The host example works without PocketIC.

## [0.1.1] - 2026-11-30

### ✨ Added

- Follow a document to its entry, include entries across a page, and browse the documents linked to an entry in score order.

## [0.1.0] - 2026-11-30

### ✨ Added

- Browse the Records and RPG stores, inspect schemas, and page through read-only queries in a browser.
