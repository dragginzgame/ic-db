# IC DB changelog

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

See the [historical changelog](../../CHANGELOG.md).
