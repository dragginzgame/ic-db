# IC DB Explorer

Run this from the IC DB checkout to open the seeded records database in your default browser.

```sh
make explorer
```

The command prepares PocketIC, builds the records canister and frontend, installs a fresh fixture, and serves the app on your machine. While the command is running, open [IC DB Explorer](http://127.0.0.1:4175/) from any browser on the same machine. For a terminal without a graphical browser, use `make explorer-serve`. Set `IC_DB_EXPLORER_PORT=0` to select a free loopback port and use the printed URL. Stop the command with Ctrl-C. The launcher bounds each session to one hour.

Use the repository’s Rust toolchain, Wasm target, Node.js 22.12 or later, and npm. The first build fetches dependencies. The browser view uses the local server and has no desktop SDK requirement.

## Browse an application's compiled schemas

From the application's Cargo workspace, run `db explorer -p my-schema`. From the schema package itself, run `db explorer`. A browser opens on a loopback URL and the store selector lists each canister and stable store key. The server reads compiled declarations only. Use `--no-open` to print the URL or `--json` to write the catalog to standard output and exit. To try the three-store fixture from this checkout, run `db explorer -p schema-browser-example` from `qualification/`.

Select an entity to give it a URL you can reopen while the local server is running. In its schema, select a reference such as `Entry.id` to open the target entity. The **Relations** table lists references declared by the selected entity. **Referenced by** lists references from other entities below it. Each row shows the referencing field, target key and lookup index. Select a linked entity to follow the relation in either direction. In the seeded records fixture, selecting an Entry in a Document row opens that record by primary key. Browser Back and Forward retrace entity and store selections.

The one-time integration belongs to the schema owner. Add `ic-db-explorer` as a **dev-dependency** with `default-features = false` and put the following host example in `examples/db-explorer.rs`. For a schema using IC DB 0.53, install the matching CLI with `cargo install ic-db-cli --version 0.53.0 --locked`. Explorer 0.7.5 accepts the same IC DB 0.53 schema types.

```toml
[dev-dependencies]
ic-db-explorer = { version = "0.7.5", default-features = false }
```

```rust
use ic_db::CompiledCanister;
use my_schema::Directory;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    ic_db_explorer::show(&[("Directory", Directory::STORES)])
}
```

Pass one label and generated `STORES` roster per canister. Labels must be nonempty and contain no slash. Each roster supplies every store's stable key and compiled schema. Version 1 JSON has a numeric `version` and a `stores` object keyed by `<canister>/<stable-key>`. Store entries contain `schema_fingerprint`, `entities` (including primary keys, fields, reference targets and indexes), and `types` (including members). The schema server exposes only store names, schema descriptions and browser assets.

The CLI runs the local Cargo example. With Cargo alone the equivalent command is `cargo run -p my-schema --example db-explorer`; pass `-- --json` to export. The example is a development target and does not run in the deployed application.

## Data view and host transport

Open **Data** on an entity. The local fixture calls the read-only `/api/browse`
adapter on the Explorer server, which reads a native page from the selected
PocketIC store. Use Next and Previous to page through live data. A reference
opens an exact primary-key lookup. Composite references use all components in
index order. Truncated values are marked and cannot be used as link keys.

For an application, serve the packaged `bundle/assets/app.js` and
`bundle/assets/index.css` with an element named `root` (its HTML id).
Set `window.icDbExplorer` **before** loading the module. The bundled TypeScript
[host interface](frontend/src/api/browse.ts) defines the page, cell and request
shapes. A host with an authenticated agent can connect several instances to
the same compiled catalog, using actual canister IDs for routing:

```js
window.icDbExplorer = {
  canisters: fleet.map(({ id, label, stores }) => ({ id, label, stores })),
  async readPage(canisterId, request, signal) {
    return signedBrowseClient.readPage(canisterId, request, signal);
  },
};
await import("/assets/app.js");
```

Here `fleet` and `signedBrowseClient` belong to the embedding application.
Each store entry contains its stable `key` and a `schema` from the compiled
catalog (`db explorer -p my-schema --json`), including its lowercase hex
`schema_fingerprint`. Supply only the catalog entries the viewer may see.
The transport returns that fingerprint, column names, rows in column order
and the opaque next cursor. Scalars use exact strings with their type supplied
by the schema. Optional absence and truncation have distinct tags. Return a
different fingerprint and Explorer requires a refreshed catalog before
showing rows. A host can enforce smaller page limits.

On an installed Canic application, the opt-in `mount_db_browse!` macro exposes
`canic_db_browse`. Supply the session accessor, caller guard and field exposure
policy. The host supplies the signed client behind `readPage`.
[Canic browse mount](https://github.com/dragginzgame/canic/blob/339291c9566a4d7d859a27b486578018710b7945/crates/canic/src/db/browse/mount.rs)

The compiled-schema launcher continues to work without a transport.

## Standalone crate

The published Explorer crate includes the compiled browser UI and seeded fixture Wasm. To run the installed binary, supply a running PocketIC server through `IC_TESTKIT_POCKET_IC_URL`. Use `ic-db-explorer` to open your browser or `ic-db-explorer serve` for a headless session. The local desktop launcher requires the checkout.

The Explorer release group owns the browser package. Before releasing changed UI or fixture code, run `make explorer-bundle` and review the refreshed assets under `bundle/`. Run `make explorer-package-check` on the committed source to verify the crate archive with registry dependencies. The normal checkout launcher builds fresh development assets.

## Source layout

The `ic-db-explorer` workspace crate serves the browser app. Its Rust entry point is [src/main.rs](src/main.rs), the React frontend lives in [frontend/src](frontend/src), and the optional [desktop crate](../ic-db-explorer-desktop/Cargo.toml) opens the same app in a Tauri window. The records canister and RPG schema live in the qualification workspace.

## Browse the fixture

Select an entity to see its fields, primary key, references and indexes. Open **Named types** for record, enum and collection definitions. The Explorer seeds **RecordsStore** with 191 synthetic rows across 31 entities. Each entity has six or seven rows. Try **Numbered** and **KeyRow** for linked records, **EnumCollectionsRow** for enum sets and maps, or **DecimalRow** for fixed-scale amounts. **Next** and **Previous** navigate two rows at a time using the fixture’s continuation. A full page may lead to a final empty page.

Every entity in the fixture catalogue supports row browsing. Entities without stored rows show an empty Records panel. The browser sends only reads. The server owns setup and teardown of the temporary database. Connecting to other application canisters requires their own authorized browsing interface.

## Follow Document and Entry relations

In **RecordsStore → Document**, click an **entry_id** to open its entry, or check **Include Entry** to show the category and amount alongside every document. In **Entry**, click **Documents** on a row to browse its documents in score order. Each related list has its own page controls.

The Explorer frontend uses its local TypeScript client for the same reads.

```ts
import { records } from "./api/records";

const page = await records.document.findMany({
  take: 20,
  select: { title: true, score: true },
  include: { entry: { select: { id: true, category: true } } },
});
```

A page accepts 1–32 documents. Including entries performs one bulk lookup inside the same canister query. Use `where: { entry_id: "1" }` for the reverse lookup. The client applies field selections to the returned objects. It preserves optional fields as `null` and exposes 64-bit integers as decimal strings.

## RPG data

Select **RpgStore** in the **Store** menu or [open the RPG store directly](http://127.0.0.1:4175/?store=RpgStore). **Character** contains 58 heroes from Dungeon Master (24), Bloodwych (16), and Baldur’s Gate II (18). Filter by exact name (try `Gothmog`) or class (`Wizard`), then click **Run query**. **Grid** contains the 400 cells of the original 20 × 20 map. Filter by terrain (try `ruins`). RPG query pages contain up to 12 results.

The fixture recreates the original deterministic profiles, portraits, mentors, inventories and map in a separate IC DB allocation, `m1.rpg.v1`. Character IDs and creation/update times come from the seed definitions. A historical canister installation would have assigned its own IDs and timestamps. Grid keeps both coordinates and uses `(x << 16) | y` as its scalar primary key. The Explorer executes filters in IC DB and reads its continuation for each page. [Frozen RPG source](https://github.com/dragginzgame/icydb-legacy/tree/6d421e3601a3d71e42af23ea5fe6b168cb6ef2ac/qualification/schema/demo/rpg/src)

## Desktop

Run `make explorer-desktop` instead of `make explorer` to open the same frontend in a Tauri window. Close the desktop window to end that session. Both modes default to port 4175. Set `IC_DB_EXPLORER_PORT=0` to use an available loopback port. Desktop builds need the native Tauri development prerequisites, including GTK 3 and WebKitGTK 4.1 development files on Linux. [Tauri system setup](https://v2.tauri.app/start/prerequisites/)

## Check the browser flow

With `make explorer-serve` running in another terminal:

```sh
cd crates/ic-db-explorer/frontend
npx playwright-core install chromium
npm test
```

Set `CHROMIUM_BIN` to use an existing compatible Chromium executable. The test reads the seeded rows in both directions, checks the returned columns against every entity in the catalogue and verifies that a write request is refused.

## Source

Ported from the Dragginz IcyDB Explorer, whose desktop crate credits `rem.codes`. The pane layout, entity list, theme tokens, desktop branding assets and Tauri setup derive from the original. The fixture client and cursor-based records view target IC DB. [Original source at 09a37df](https://github.com/dragginzgame/icydb-explorer/tree/09a37df33632c1329280f0a5f1d0154e6968159a)
