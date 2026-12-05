# Local fixture CLI

```sh
make m0-setup   # once: explicitly prepare the local PocketIC server
make db         # install the binary and matching fixture Wasm
db              # open the console
```

The default executable is `~/.local/bin/db`. Put the install prefix’s `bin` directory
on `PATH`. To choose another prefix, use `make db DB_INSTALL_PREFIX=/your/prefix`.
A Cargo install supplies the CLI binary alone. For fixture commands, `make db`
installs the matching Wasm at `<install-prefix>/share/ic-db/m1/records.wasm`.
The binary uses the launcher in the checkout it was built from, or connects
to a running server via `IC_TESTKIT_POCKET_IC_URL`. Use `db explorer` in a
schema package to inspect its compiled declarations through Cargo alone. [Explorer setup](../../crates/ic-db-explorer/README.md#browse-an-applications-compiled-schemas)

At the `db>` prompt, use `entities`, `schema`, `status`, `query Entry --limit 3`,
`query Entry --min 40 --select id,amount`, `help` or `quit`.
From the shell, run a single command or inspect its options:

```sh
db entities --json
db schema Document --json
db query Entry --order-by amount --desc --top 2 --select id,amount
db query --help
```

`schema --json` writes one JSON document to stdout for a single invocation;
failures use stderr and a nonzero exit status. Entity selection includes its
reachable named types, while `schema_fingerprint` identifies the whole schema.
The `source` is `local_fixture`. Types and `info` contain the same display text
as the tables; this output is not a schema import format or remote API contract.

Each database call reports query/update kind, local call duration to two decimal
places and cycles charged below the command's results. JSON and failed-command
statistics use stderr. Cycles are the canister's observed balance
decrease, not an instruction-based estimate; compact millions also show the exact
integer. Queries in this fixture can charge zero cycles while still doing work.
Durations exclude simulator startup, fixture installation/seeding and balance
sampling. Start `db` once and enter several commands to reuse that setup.
Aggregates and migrations show each constituent database call separately.

`--top` ranks rows. For example, `--select id,amount --top 2` returns up to two projected rows. An aggregate such as `--select category,count` uses `--limit` to bound the complete group result. The CLI checks selector syntax and rejects aggregate selectors with `--top` before starting the fixture.

For an aggregate that spans messages, run `db aggregate Entry --select category,count --limit 8 --page-size 2`. The console advances the job and follows its output cursors. Here `--limit 8` caps the selected groups and `--page-size 2` requests two per response. For retained DISTINCT keys, use `--select distinct:amount --page-size 2` and leave `--limit` at its default. [Rust retained-job API](runtime.md#retained-aggregate-jobs)

Use `db aggregate --help` for each entity’s supported selectors. `--group-min`
and `--group-max` are inclusive bounds on completed groups, applied before
ordering and paging. Use the result type for each bound. For example,
`db query Document --select entry_id,min:note --group-min ''` tests a text
bound against the empty string. Inside the console, quote empty strings and
values containing spaces. The prompt splits shell-style words without expanding
variables or wildcards.

## Interactive sessions and paging

At the `db>` prompt, successive commands use the same temporary canister
until `quit` or end of input, with a
one-hour total command limit for a server started by the console.
Use ↑/↓ to recall commands and ←/→ to edit them. Ctrl-C clears the current
input; Ctrl-D on an empty line exits. History retains the last 100 commands in
this session only. Interactive input accepts one command at a time; piped stdin
continues to accept multiple command lines.

`Entry` is the default entity. Copy the returned hexadecimal cursor into `--after`
in the same session with the same entity, filters, order, projection and DISTINCT setting.
You can change page limits between calls. `--limit` bounds returned rows (1–32) and `--work`
bounds examined candidates (1–512). IC DB applies its output bound automatically. An empty page can still have a next cursor. A sorted page that cannot continue returns an error when there are more matches than fit. Use `--top N` for an intentional ranked subset or an index-backed order to follow pages. `--order-by` uses a complete
ordered path or the bounded complete sort above; `--desc` reverses the whole order.
Each field accepts `:asc` or `:desc`. For example, `--order-by category:asc,amount:desc` maps to
`.order_asc(Entry::CATEGORY).order_desc(Entry::AMOUNT)`. Omitted directions default to ascending.

## Fixture data and inspection

Each console session starts with a fresh PocketIC fixture. Use `db query Entry --limit 3`
to read seeded rows. `db entities` lists declared entity names alphabetically with a **Columns** count.
The count includes the primary key and optional fields; nested fields are not
expanded. `--json` emits an array of `{ "name": "Entry", "columns": 3 }` objects
to stdout, with call statistics on stderr.

`db count ENTITY` supports every listed entity and reads its
maintained metadata; an empty entity returns zero. For example, `db count SetRow`.
`db schema` presents generated fields and indexes in bordered tables, with the
primary key first and separate Type, Optional and Info columns. Info contains
byte/item/entry limits, including list-element bounds. `db status` shows the
schema fingerprint, database incarnation, Entry revision and stable-memory size
in 64 KiB pages.
Use `db schema EnumRow` or `db schema Document` to select one exact declared
entity name. Only its reachable named types are included; recursive definitions
appear once and references retain their target names. Inside the console, use
`schema EnumRow`. Unknown names report an error; omit the name to see all entities.
`query` reads Entry, Document, DecimalRow or BinaryObject through the fluent engine and displays the chosen
record shape, work counts and continuation cursor.
For an installed application that exposes Canic inspection, use `canic db inspect --help`.
