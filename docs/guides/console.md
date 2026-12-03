# Local fixture CLI

```sh
make m0-setup   # once: explicitly prepare the local PocketIC server
make db        # install/update the binary; does not start the console
db             # open the console
```

At the `db>` prompt, use `entities`, `schema`, `status`, `query Entry --limit 3`,
`query Entry --min 40 --select id,amount`, `help` or `quit`.
For one command, try:

```sh
db entities
db entities --json
db schema Document --json
db schema --json > schema.json
db query Entry --category 1 --order-by id --desc --select id,amount
db query Entry --min 100 --work 2
db query Document --entry-id 1 --order-by score
db query Document --select id
db query Entry --order-by amount --desc --top 2 --select id,amount
db query Entry --order-by category:asc,amount:desc --top 3 --select id,amount
db query Entry --order-by category:desc --select category --distinct --top 1
db migration-demo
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

For repeated commands, launch `db` without arguments. Wait for `db>`, then enter
`count Document`, `query Entry` or `aggregate Entry --select count --work 2`.
The same temporary canister stays open until `quit` or end of input, with a
one-hour total command limit for a server started by the console.
Use ↑/↓ to recall commands and ←/→ to edit them. Ctrl-C clears the current
input; Ctrl-D on an empty line exits. History retains the last 100 commands in
this session only. Interactive input accepts one command at a time; piped stdin
continues to accept multiple command lines.

`Entry` is the default entity. Copy the returned hexadecimal cursor into `--after`
with the same entity, filters, order and projection. The old `--after ID` syntax
is retired. Limits may change: `--limit` bounds returned rows (1–32), `--work`
bounds examined candidates (1–512). IC DB applies its output bound automatically. An empty page can still have a next cursor. A sorted page that cannot continue returns an error when there are more matches than fit. Use `--top N` for an intentional ranked subset or an index-backed order to follow pages. `--order-by` uses a complete
ordered path or the bounded complete sort above; `--desc` reverses the whole order.
Each field accepts `:asc` or `:desc`; omitted directions and the implicit primary
tie-breaker are ascending. The fluent equivalent is
`.order_asc(Entry::CATEGORY).order_desc(Entry::AMOUNT)`.
Installation defaults to `~/.local/bin/db`; keep `~/.local/bin` on `PATH`.
The [CLI crate](../../crates/ic-db-cli/Cargo.toml) ships the `db` binary and owns the shared fixture types.
Cargo installs the binary alone. Database commands also require the matching fixture Wasm at
`<install-prefix>/share/ic-db/m1/records.wasm` and a prepared PocketIC server.
Set `IC_TESTKIT_POCKET_IC_URL` to use an existing server. For the complete local setup use `make m0-setup` and `make db` from the matching checkout.
Override the prefix with `make db DB_INSTALL_PREFIX=/your/prefix`.

The current console reads an explicitly labelled, temporary M1 database with six
`Entry` rows, three `DecimalRow` samples, one record each for `Document`, `WideNumbers`, `BinaryObject`, `NarrowNumbers` and `IdentityRow`,
and an empty `OptionalLink` entity showing an optional self-reference,
running in local PocketIC. Each session starts fresh and is discarded on exit.
`db entities` lists declared entity names alphabetically with a **Columns** count.
The count includes the primary key and optional fields; nested fields are not
expanded. `--json` emits an array of `{ "name": "Entry", "columns": 3 }` objects
to stdout, with call statistics on stderr.
It uses the current local fixture's schema, including entities beyond the demo
query roster. `db count ENTITY` supports every listed entity and reads its
maintained metadata; an empty entity returns zero. For example, `db count SetRow`.
Main help alphabetizes commands, uses terminal colours (respecting `NO_COLOR`) and keeps
redirected output plain; detailed options remain under each command's `--help`.
`db schema` presents generated fields and indexes in bordered tables, with the
primary key first and separate Type, Optional and Info columns. Info contains
byte/item/entry limits, including list-element bounds; type names stay uncluttered. The CLI
uses `ic-host-text`, as IcyDB's describe renderer did. `db status` contains the
full manifest fingerprint, incarnation, Entry revision and physical pages.
Use `db schema EnumRow` or `db schema Document` to select one exact declared
entity name. Only its reachable named types are included; recursive definitions
appear once and references retain their target names. Inside the console, use
`schema EnumRow`. Unknown names report an error; omit the name to see all entities.
`query` reads Entry, Document, DecimalRow or BinaryObject through the fluent engine and displays the chosen
record shape, work counts and continuation cursor. Terminal layout belongs to
the CLI, not the runtime.
For an installed application that exposes Canic inspection, use `canic db inspect --help`.
The installed fixture lives under the prefix's `share/ic-db/m1`; PocketIC still
uses this checkout's explicitly prepared `.tools/testkit-server` server.
