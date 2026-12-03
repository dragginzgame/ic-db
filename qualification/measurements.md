# Qualification measurements and historical receipts

This independent workspace contains disposable M0 mechanism probes and an M1
test host consuming the actual product library. The product crate has no dependency
on this workspace. Published suppliers and exact
resolved versions are recorded in [Cargo.lock](Cargo.lock).

IC DB uses IC Storage 0.80.6 named allocations and its V1 directory and B-tree. Stores created with 0.80.0 through 0.80.5 reopen directly. Existing 0.78 and 0.79 backing requires export with the previous release and import into fresh storage. IC DB owns the row, index and job codecs.

In a native cross-version check, Storage 0.80.0 refused all 262,144 bytes of a populated 0.78.9 backing intact. The previous release reopened the allocation and read the original value.

Storage 0.80 records codec bounds in the map header. Raw DB probes use the physical 512-byte variable key bound and an unbounded byte value. Opening with different bounds refuses before writing. The installed count witness preserved stable backing across an ordinary upgrade.

The CLI and standalone qualification endpoints exchange positional Postcard in private
fixture frames. Admission checks the method and direction before copying the body. The
frame is capped at 64 KiB and each method decodes exactly one value of its declared fixture type. Rebuild the CLI and its fixture together. The
mixed-lifecycle fixture owns its guarded `mixed_read` and `mixed_write` methods and uses Canic’s ordinary application Wire budgets. Its separate `canic_db_inspect` mount reports the status of the designated source store, `m1.mixed.source.v1`, under Canic’s 256-byte inspection contract.
The archived-console test speaks the old format only to its v0.33.1 artifact.

With the named-struct worktree as the 0.275.0 control, the 0.276.0 adoption
and shared protocol cleanup reduced the mixed-lifecycle fixture from 1,338,573
to 1,328,095 uncompressed Wasm bytes. The code section went from 1,275,254 to
1,264,826 bytes. Both runs passed the eight installed lifecycle tests.

Probe schemas are synthetic examples of generic database invariants. Names such
as users and mappings in existing fixtures do not prescribe product entities or
establish application compatibility. The private Toko GitHub repository is a
separate tier-2 coverage target; the obsolete local checkout is not evidence.

## Primary-key-backed reverse references

The installed fixture compares the same parent and two child entities with and without explicit secondary indexes on the referencing field. Both layouts use the primary key for integrity checks. The comparison measures the cost of retaining a secondary query index. Each journey starts with fresh storage, rejects insertion without a parent, inserts the parent and children, then upgrades the canister. The first deletion leaves one child and must fail. Retrying with all children in the batch must succeed. Instruction counts include opening the store. Cycles measure the complete update.

| Operation | With index, instructions | Without index, instructions | With index, cycles | Without index, cycles |
| --- | ---: | ---: | ---: | ---: |
| Insert one scalar-key child | 755,443 | 675,071 | 7,753,783 | 7,673,411 |
| Reject parent deletion with scalar child | 554,214 | 534,118 | 7,553,516 | 7,533,420 |
| Delete parent and scalar child | 865,513 | 781,869 | 7,864,201 | 7,780,557 |
| Insert 31 composite-key children | 7,875,428 | 4,081,396 | 14,873,849 | 11,079,817 |
| Reject deletion of parent and 30 children | 3,618,873 | 2,466,671 | 10,618,256 | 9,466,054 |
| Delete parent and all 31 children | 8,509,839 | 4,780,686 | 15,508,608 | 11,779,455 |

After upgrade, the scalar case had one fewer secondary entry (33 key/value bytes). The composite case had 31 fewer (1,271 bytes). These counts exclude allocator overhead. The matched release Wasms were 313,508 and 313,225 bytes, respectively, with code sections of 290,393 and 290,159 bytes.

To reproduce from the repository root with the prepared simulator:

```sh
export IC_DB_REVERSE_DIR="$PWD/qualification/target/evidence/primary-reference"
mkdir -p "$IC_DB_REVERSE_DIR"
for layout in primary-reference secondary-reference-control; do
    cargo build --manifest-path qualification/Cargo.toml --locked --release \
        --target wasm32-unknown-unknown -p ic-db-records-benchmark-canister --features "$layout" || exit 1
    cp qualification/target/wasm32-unknown-unknown/release/ic_db_records_benchmark_canister.wasm "$IC_DB_REVERSE_DIR/$layout.wasm"
done
bash scripts/with-pocketic.sh cargo test --manifest-path qualification/Cargo.toml --locked \
    -p ic-db-m0-rollback-driver --test primary_reference -- --ignored --nocapture
```

## Composite primary key investigation

IC DB supports a scalar primary field or up to four required primary fields. Choose a compound key when it identifies the row throughout its lifetime. An independent scalar ID can retain its identity through a change to a compound unique key. [Implementation issue](https://github.com/dragginzgame/ic-db/issues/47)

### Four-field primary keys and leading equality scans

The installed fixture inserted 128 links and then 128 strongly referencing receipts. The pair uses `(owner, peer)`. The four-field layout adds two Nat8 fields derived from the peer and pages by owner in the same logical order. Both have one status index. The driver checked exact hits and misses, all four pages and cursor resumption across upgrade.

| Measure | Two-field primary key | Four-field primary key |
| --- | ---: | ---: |
| Uncompressed Wasm bytes | 394,659 | 395,625 |
| Insert 32 links, instructions (rows 33–64) | 9,265,262 | 9,561,978 |
| Same insert, cycles | 16,259,916 | 16,556,632 |
| Exact hit, instructions | 530,067 | 547,946 |
| First five-row page, instructions | 680,046 | 753,647 |
| Row and index entry bytes for 128 links | 6,144 | 7,168 |
| Row and index entry bytes including 128 receipts | 12,032 | 13,568 |

On the same workload the previously qualified two-field baseline used 388,598 Wasm bytes and 675,489 instructions for its first page. The current two-field build grew by 6,061 bytes and the page cost grew by 0.67%. Its second 32-row insert was within 0.04% of baseline.

A separate engine regression uses all 16 combinations of four binary-valued fields. Fixing one, two and three leading fields examines exactly eight, four and two entries respectively. A count fixing the first two examines four entries with zero row fetches. Skipping the second field leaves later equalities as row filters.

### Composite key and query planner cleanup

Compared with DB 0.51.1, the following deltas include the planner, key decoder, generated key conversions, row goals and benchmark layout refactor. Each layout used the same endpoints and inputs before and after. The write inserted rows 33–64 in one batch. The query returned five rows for one owner.

| Layout | Uncompressed Wasm bytes Δ | Insert instructions Δ | Insert cycles Δ | Exact hit instructions Δ | First page instructions Δ |
| --- | ---: | ---: | ---: | ---: | ---: |
| Nat64 ID and a unique pair | +323 | −854 | −854 | +48 | +642 |
| Packed Nat64 ID | +257 | −278 | −278 | −1 | +176 |
| Two-field primary key | +279 | −278 | −278 | +6 | −2,417 |
| Four-field primary key | +276 | −278 | −278 | +6 | −4,917 |

An intermediate run isolated the streaming decoder and macro conversions from the row-goal and fixture edits. Compared with the planner-only build, these changes added 479 Wasm bytes in each layout. The first page used 2,480 fewer instructions for the pair and 4,980 fewer for the four-field key. A separate PocketIC run inserted links with the 0.51.1 Wasm, upgraded to the refactored Wasm between pages, resumed the old cursor and inserted all 128 referencing receipts in each layout.

### Installed native composite layout

The same PocketIC driver inserted 128 associations keyed by two Nat32 values, read an exact hit and miss, paged a fixed owner in peer order, then inserted 128 referencing receipts. Both layouts include a status index and an index for incoming references. The query resumed its existing cursor after a stopped canister upgrade between pages two and three. The two principals and ULID/Account cases are separately covered by native integrity tests.

| Measurement | Nat64 ID + compound unique | Native pair |
| --- | ---: | ---: |
| Insert rows 32–63, IC instructions | 15,121,892 | 9,266,618 |
| Same update, charged cycles | 22,116,550 | 16,261,272 |
| Exact hit / miss, IC instructions | 638,159 / 567,334 | 529,630 / 527,920 |
| First five-row page, IC instructions | 997,009 | 674,270 |
| Serialized continuation, bytes | 51 | 47 |
| Insert receipts 32–63, IC instructions | 13,882,575 | 12,856,590 |
| Association row / index bytes | 3,840 / 6,528 | 2,816 / 3,328 |
| Row / index bytes including receipts | 6,528 / 9,728 | 5,504 / 6,528 |
| Uncompressed Wasm / code-section bytes | 381,151 / 355,262 | 380,680 / 354,855 |

Each call opens the store. Byte counts sum the occupied keys and values, excluding tree overhead and reserved pages. The Wasm comparison is between matched layouts built with the new engine and identical exports. Wider natural keys increase the owner bytes carried by other indexes. These measurements apply to the eight-byte pair.

### Three-column primary-key experiment (2026-12-02)

An isolated prototype at `9ab606fa` added an inline three-component row identity
and a scan bound for partially fixed primary keys. The comparison used installed
PocketIC canisters, 256 rows interleaved across 8 owners, 4 projects per owner
and 8 items per project, eight update batches of 32, and one additional
nonunique status index on both layouts. The baseline used a deterministic
16-byte ULID and a unique ordered index over the three natural fields. The ULID
was derived from the fixture ordinal, so the baseline incurs no entropy cost.
The candidate used those fields directly as the primary key. Narrow fields were
three Nat32s (12 encoded key bytes). Wide fields were a 29-byte Principal and
two ULIDs (62 encoded key bytes). Both fixtures opened the store on every call.
Each logical listing used pages of five, verified every row and its order, and
resumed after a stopped canister upgrade between the first and second page.

| Measurement (baseline → native triple) | Narrow key | Wide key |
| --- | ---: | ---: |
| Instructions, all 256 inserts | 145,612,466 → 83,656,246 | 164,774,409 → 113,740,351 |
| Charged cycles, all 256 inserts | 201,575,088 → 139,618,836 | 220,737,431 → 169,703,229 |
| First 32 inserts, instructions | 12,238,618 → 7,536,436 | 13,321,954 → 9,465,111 |
| Next 32 inserts, instructions | 16,499,744 → 9,850,103 | 18,437,710 → 13,049,149 |
| Exact hit, instructions | 840,920 → 552,368 | 964,551 → 776,214 |
| Exact miss, instructions | 747,076 → 551,352 | 863,384 → 770,106 |
| First page by owner, instructions | 1,232,586 → 717,638 | 1,310,515 → 1,005,620 |
| First page by owner and project, instructions | 1,232,910 → 766,478 | 1,401,966 → 1,071,764 |
| Occupied row and index key/value bytes | 34,048 → 17,408 | 60,416 → 69,376 |
| First continuation, bytes | 55 → 51 | 105 → 101 |

The wide triple wrote faster even though its encoded storage grew by 35 bytes
per row. Each nonunique status entry carries the primary key twice, once as
the suffix and once as the owner value. Substituting a 62-byte key for a
16-byte ULID costs 92 bytes per status entry. Subtracting those entries from
the measured totals gives a saving of 57 bytes per row for the wide layout
without that index. These are occupied bytes, excluding allocator overhead.

Raising the arity alone used only the first component to narrow a partial-key
scan. In the wide workload, the first page restricted by owner and project
examined 21 rows for five results and cost 1,530,715 instructions. Keeping
the full contiguous equality prefix examined five and cost 1,071,764.
Across both pages, this reduced candidates from 32 to eight. The one-component
prefix scanned exactly its 32 results across the complete listing.

To isolate the cost to existing applications, the same surrogate fixtures were
also built and run on the candidate engine. Their uncompressed modules grew
by 2,141 bytes (narrow) and 2,156 bytes (wide). The existing two-column
qualification fixture grew from 388,598 to 390,769 bytes. Its second 32-row
insert increased from 9,268,170 to 9,286,651 instructions and its first page
from 675,489 to 677,022. The control also verified its incoming references.
Three-column incoming references, four-column keys and production compatibility
were outside this prototype. The baseline release in this comparison admitted up to two primary fields.

### Check against a consumer schema

At Toko commit `7b9c1c71`, all 69 entity declarations in the shared canister schema specify a single primary field. Seventeen declare a two-field unique index. These declarations show how the consumer uses today's API. Two different modeling needs are visible in the schema and call sites:

- Discovery records one association per `(wallet, project)`, both Principals. Its write operation explicitly chooses that pair for insert-if-absent. The ledger maintains a balance per `(collection_id, account)`, a ULID and an Account, and looks up that pair to update a quantity. Both are candidates for expressing the pair as the row identity while preserving the named fields and their types. [Association schema](https://github.com/dragginzgame/toko/blob/7b9c1c71d266901a8dcb604479840ec03369bedf/crates/toko-schema/src/canister/discovery_shard/entity.rs#L12) · [Association write](https://github.com/dragginzgame/toko/blob/7b9c1c71d266901a8dcb604479840ec03369bedf/apps/toko/discovery_shard/src/ops/mod.rs#L17) · [Balance schema](https://github.com/dragginzgame/toko/blob/7b9c1c71d266901a8dcb604479840ec03369bedf/crates/toko-schema/src/canister/project_ledger/entity.rs#L32) · [Balance update](https://github.com/dragginzgame/toko/blob/7b9c1c71d266901a8dcb604479840ec03369bedf/apps/toko/project_ledger/src/ops/mutations.rs#L52)
- A generator layer has its own ULID. Its position is unique within a generator, and parts reference the layer by ID. That ID can survive reordering. Token holdings provide another boundary: the unique `(token_id, copy_number)` constraint applies only when a copy number exists. A primary key must identify every row. Both cases justify keeping scalar primary keys and alternate unique constraints. [Layer and part](https://github.com/dragginzgame/toko/blob/7b9c1c71d266901a8dcb604479840ec03369bedf/crates/toko-schema/src/canister/project/generator_studio.rs#L39) · [Token holding](https://github.com/dragginzgame/toko/blob/7b9c1c71d266901a8dcb604479840ec03369bedf/crates/toko-schema/src/canister/project_ledger/entity.rs#L296)

A first design should specify typed lookup and reference construction, component order and immutability, schema inspection, and explicit migration from a surrogate ID. Include heterogeneous types and the existing encoded-key size limit. Existing deployments can keep their current declarations. Toko provides examples for evaluating this general contract. No consumer migration is implied.

### Installed comparison

The benchmark inserts 128 links across eight owners and 16 peers in interleaved owner order. Both builds include one nonunique status index. The baseline supplies an independent Nat64 ID and a unique index on `(owner, peer)`. The packed layout derives both Nat32 values from its Nat64 ID. Both return the same logical record. This tests the cost of these two application layouts using released key types. It does not measure a hypothetical tuple codec, independent per-component references, or general composite-key support.

| Measured on PocketIC | Scalar ID + unique pair | Packed Nat64 pair |
| --- | ---: | ---: |
| First insert, instructions / cycles | 745,280 / 7,739,705 | 661,717 / 7,656,138 |
| Insert row 128, instructions / cycles | 1,220,121 / 8,214,584 | 906,032 / 7,900,491 |
| Insert rows 65–96, instructions / cycles | 16,160,415 / 23,154,959 | 9,336,301 / 16,330,841 |
| Exact lookup hit, instructions | 602,922 | 489,082 |
| Exact lookup miss, instructions | 549,421 | 503,630 |
| Traverse one owner's 16 links over four pages, instructions | 3,511,346 | 2,413,472 |
| Serialized continuation, bytes | 51 | 47 |
| Row entries / occupied key and value bytes | 128 / 3,840 | 128 / 2,816 |
| Secondary entries / occupied key and value bytes | 256 / 6,528 | 128 / 3,328 |
| Uncompressed Wasm / code section, bytes | 374,994 / 349,511 | 374,221 / 348,899 |

Each call opens the store. Exact reads use the generated compound unique lookup or a direct primary-key get. The range is `owner == 3` ordered by peer, or the inclusive packed primary-key range from `(3, 0)` through `(3, u32::MAX)`. The driver checks every logical result and continuation against the expected order. Cycles are whole update-call balance deltas. Storage totals exclude tree overhead, metadata and reserved pages. The Wasms have the same exported methods. Their size difference includes the generated entity, lookup and query code reachable for each layout and gives no estimate of the code size of a general tuple-key implementation.

### Where the tradeoff changes

- **Stable identity and references.** An independent ID lets the pair change under a unique constraint while references to the row keep working. A change to a packed identity requires a new row key and repointing incoming references. An `Id<Link>` works with the packed scalar today. Packing also removes the separately declared owner and peer fields, so this compact layout cannot enforce independent foreign keys on those components. Retaining them would require storage and an invariant that they agree with the packed ID.
- **Key width and additional indexes.** Both primary keys in this fixture are eight bytes, so every status entry has the same width. For a 16-byte natural identity replacing an eight-byte ID, each *other* nonunique secondary entry costs 16 extra bytes under the current codec, eight each in the key suffix and the owner value. Each other unique entry costs eight extra bytes in its owner value. A direct reference field also carries a wider key. For two Nat64 components the eliminated unique-pair entry would save 33 bytes per row (nine namespace bytes, 16 component bytes, eight owner bytes). Three other nonunique indexes alone would more than offset that saving. This is byte accounting under fixed-width assumptions, not an installed measurement.
- **Schema compatibility.** The original packed comparison admitted one nonoptional primary field. Typed IDs, generated accessors, reference checks and cursors all use that admitted scalar encoding. Schema copy preserves row identity and primary-key type. A deployed surrogate-to-natural rekey needs an explicit migration of rows and inbound references even when both representations use Nat64. Existing cursors cannot be carried across the change.
- **Measurement scope.** The installed native comparison above covers equal-width keys with secondary indexes and incoming references. Installed costs for wider Principal and Account pairs remain unmeasured.

Frozen IcyDB keeps primary-key component encoding separate from relation indexing. IC DB's existing scalar contract provides the direct-lookup control here. [Frozen primary-key component encoder](https://github.com/dragginzgame/icydb-legacy/blob/6d421e3601a3d71e42af23ea5fe6b168cb6ef2ac/crates/icydb-core/src/db/data/structural_field/primary_key_component/encode.rs)

From the repository root:

```sh
out="$PWD/qualification/target/evidence/link-identity"
mkdir -p "$out"
for layout in link-identity packed-link native-link quad-link; do
  cargo build --manifest-path qualification/Cargo.toml --locked -p ic-db-records-benchmark-canister --features "$layout" --target wasm32-unknown-unknown --release || exit 1
  cp qualification/target/wasm32-unknown-unknown/release/ic_db_records_benchmark_canister.wasm "$out/$layout.wasm"
done
IC_DB_LINK_DIR="$out" bash scripts/with-pocketic.sh cargo test --manifest-path qualification/Cargo.toml --locked -p ic-db-m0-rollback-driver --test link_identity -- --ignored --nocapture
```

## Embedded scalar references

Two fresh PocketIC canisters run the same Wasm and store schema. One layout stores an optional Nat64 reference at the top level. The other stores that optional Nat64 inside a required one-member record. Each layout has one nonunique reverse index. The driver measures a full write including store open and batch commit. Cycles cover the whole update call. Before testing restricted deletion, the driver traps after a successful repoint, verifies that all stable bytes match the pre-call backing, then upgrades.

| Operation | Flat instructions | Embedded instructions | Flat cycles | Embedded cycles |
| --- | ---: | ---: | ---: | ---: |
| Refuse insert with missing target | 528,058 | 529,890 | 7,532,730 | 7,534,564 |
| Insert target and owner in one batch | 860,400 | 861,678 | 7,865,110 | 7,866,390 |
| Refuse deletion of referenced target after upgrade | 572,767 | 598,434 | 7,578,439 | 7,604,108 |
| Repoint owner, insert new target, delete old target | 1,066,996 | 1,074,212 | 8,072,054 | 8,079,272 |
| Unlink owner and delete target | 972,723 | 979,049 | 7,977,781 | 7,984,109 |

The layouts returned the same outcomes. The embedded path cost 0.15% more instructions for the successful insert and 4.48% more for the refused deletion in this fixture. Native tests also exercise an optional parent record, absent members, a zero-valued key, and reopening the reference index.

```sh
cargo build --manifest-path qualification/Cargo.toml --locked -p ic-db-records-benchmark-canister --features embedded-reference --target wasm32-unknown-unknown --release
IC_DB_REFERENCE_WASM="$PWD/qualification/target/wasm32-unknown-unknown/release/ic_db_records_benchmark_canister.wasm" \
  bash scripts/with-pocketic.sh cargo test --manifest-path qualification/Cargo.toml --locked -p ic-db-m0-rollback-driver --test embedded_reference -- --ignored --nocapture
```

## Filtered queue index

The installed fixture compares `(pending, priority)` with `(priority) filter(pending = true)` on two fresh canisters running the same Wasm. Both use Nat64 row IDs and Nat32 priorities. The driver inserts 96 completed and four pending rows, moves one completed row into the queue and one pending row out, and reads the queue in priority and ID order with a two-row page limit. It traps after a further change, compares all stable bytes, upgrades, and checks the ordered IDs again.

| Operation | Compound instructions | Filtered instructions | Compound cycles | Filtered cycles |
| --- | ---: | ---: | ---: | ---: |
| Insert third batch of 32 completed rows | 10,216,549 | 5,603,348 | 17,219,492 | 12,606,293 |
| Insert four pending rows | 1,818,352 | 1,743,367 | 8,821,216 | 8,746,233 |
| Move one row into queue | 1,060,136 | 888,038 | 8,063,002 | 7,890,906 |
| Move one row out of queue | 1,099,766 | 957,193 | 8,102,630 | 7,960,059 |

The compound index held 100 entries totaling 3,000 key and value bytes. The filtered index held four totaling 116 bytes. This counts occupied index entries and excludes tree overhead and reserved stable pages. The three pre-upgrade page calls (two result pages and the final empty page) totaled 2,010,351 instructions for the compound index and 1,963,489 for the filtered index. Page costs include reopening the store. The comparison supports the filtered declaration for a sparse queue with frequent completed-row writes.

For the ordinary unfiltered fluent workload, the benchmark Wasm grew from 359,933 to 360,911 bytes (+978), including 944 additional code-section bytes. Across its 18 query calls, instructions changed by +146 to +272 relative to the query-explanation worktree.

```sh
cargo build --manifest-path qualification/Cargo.toml --locked -p ic-db-records-benchmark-canister --features filtered-queue --target wasm32-unknown-unknown --release
IC_DB_QUEUE_WASM="$PWD/qualification/target/wasm32-unknown-unknown/release/ic_db_records_benchmark_canister.wasm" \
  bash scripts/with-pocketic.sh cargo test --manifest-path qualification/Cargo.toml --locked -p ic-db-m0-rollback-driver --test filtered_queue -- --ignored --nocapture
```

## Query explanations with diagnostics disabled

Before and after adding the optional `explain` feature, `make m2-fluent-workload` produced a 359,933-byte uncompressed benchmark Wasm with a 335,131-byte code section. All 18 installed fluent query calls returned the same results and instruction counts across the settled and post-upgrade runs. These measurements cover the ordinary fetch path with the feature disabled.

## Auto-increment integer keys

The installed fixture compares the second committed insert into five otherwise matching entities with one nonunique index. Each case starts with its own canister. The call opens the store, stages the input and commits. Write counts and bytes come from the stable-memory interface. Key lengths are measured from the stored row and index entries.

| Primary key | Instructions | Cycles | Stable writes | Bytes written | Row / index key bytes |
| --- | ---: | ---: | ---: | ---: | ---: |
| Generated Nat32 | 826,946 | 7,832,249 | 5 | 1,510 | 9 / 14 |
| Supplied Nat32 | 806,520 | 7,811,823 | 5 | 1,510 | 9 / 14 |
| Generated Nat64 | 834,564 | 7,839,867 | 5 | 1,582 | 13 / 18 |
| Supplied Nat64 | 812,816 | 7,818,119 | 5 | 1,582 | 13 / 18 |
| Generated ULID | 823,744 | 7,830,944 | 5 | 1,726 | 21 / 26 |

The same driver traps after the third insert, compares all stable bytes to their pre-call contents, upgrades the canister and retries. Run from the repository root:

```sh
cargo build --manifest-path qualification/Cargo.toml --locked -p ic-db-records-benchmark-canister --features integer-identity --target wasm32-unknown-unknown --release
IC_DB_IDENTITY_WASM="$PWD/qualification/target/wasm32-unknown-unknown/release/ic_db_records_benchmark_canister.wasm" \
  bash scripts/with-pocketic.sh cargo test --manifest-path qualification/Cargo.toml --locked -p ic-db-m0-rollback-driver --test integer_identity -- --ignored --nocapture
```

## SQLite reference and IC DB measurements

SQLite is the only external database used for result comparisons. Run `make m2-sqlite-reference` for native result checks, including 195 scalar cases at three populations on balanced and skewed data. After `make m0-setup`, run `make m2-listing-costs`, `make m2-sort-costs` and `make m2-ranked-listing` for installed listings, ordering and ranking against SQLite.

`make m2-query-matrix` checks IC DB results against independently calculated tuples and records handler instructions in `queries.csv`. The `m2-fluent-workload`, `m2-keyset-workload`, `m2-aggregate-workload` and `m2-count-workload` targets exercise individual workloads. `make m4-indexed-growth` checks reachable operations, the 8-to-32-entity Wasm budget and eight fluent shapes at 128 and 256 entities. These commands use the IC DB fixture and PocketIC.

Earlier cross-engine measurements and their commands are historical receipts. The [last comparison matrix](https://github.com/dragginzgame/ic-db/blob/v0.42.5/qualification/README.md#comparison-with-frozen-icydb) and its runners belong to v0.42.5.

## Query and schema inspection cleanup after 0.42.3

The control was `v0.42.3` (`8064ee1`). Both runs used the same lockfiles, release
profile, fixture schemas and PocketIC workload. The query-measurement canister
went from 984,993 to 984,812 uncompressed Wasm bytes (−181). Its code section
went from 926,661 to 926,479 bytes (−182).

| Matched workload | Observations | Median handler instruction change | Range |
| --- | ---: | ---: | ---: |
| Records sorting, including refusals and post-upgrade calls | 54 | +0.009% | −0.001% to +0.173% |
| Membership, empty text, ordinary scan and blob reads | 16 | −0.012% | −0.022% to +0.037% |
| Nested-path fixture reads, including indexed and flat controls | 70 | +0.256% | +0.005% to +1.384% |
| Unindexed nested-path fixtures, descending sort with and without a filter, including the flat control | 16 | +0.037% | +0.008% to +1.134% |

The records sorting calls had a median charged-cycle increase of 0.004%.
The initial implementation that returned the value to the sorter before
encoding it cost 0.94% more instructions at the median on those same calls.
The selected implementation encodes within the field reader's flat or nested
branch. On the 32-path fixture, a descending sort on the first nested member
took 847,062 → 847,134 instructions. With a lower-bound filter it took
830,700 → 840,122 instructions.

`toko-cloc -d 1` counted 93,927 → 93,898 Rust lines across both workspaces,
including a regression for bounds on distinct children or parents. The library
and application category went from 18,083 to 18,077 lines.

## Schema admission and timestamp cleanup after 0.42.2

The control was the working tree after the field codec and membership cleanup below.
With the same entity roster and release profile, the query fixture shrank from
985,406 to 984,993 uncompressed Wasm bytes and the retained console from
1,155,852 to 1,155,439 bytes. Both saved 413 bytes before external optimization.

All 16 PocketIC cases in `make m2-filter-costs` matched on results, keys examined,
rows fetched and handler instructions. These cases cover membership, empty text,
ordinary scanning and blob lookups. The native nested-record test covers absent
parents. The cost of resolving an absent parent was not measured separately.

The local-schema fixture invokes `build_schema!()` and checks the generated
fingerprint against three independently selected entities. Its 738-byte generated
Rust file and the shared producer fixture’s 4,600-byte file each matched their
respective controls byte for byte.

## Field codec and membership cleanup after 0.42.2

The control was the released `v0.42.2` (`30382d9`). Both builds used the same lockfile, entity roster and release profile. The sizes include the combined changes to generated codecs, field resolution and job resume. They measure the whole fixture before external Wasm optimization.

| Records canister build | Wasm before | Wasm after | Change | Code section before → after |
| --- | ---: | ---: | ---: | ---: |
| Query measurements | 986,503 | 985,406 | −1,097 | 928,141 → 927,074 |
| Retained console | 1,157,006 | 1,155,852 | −1,154 | 1,098,295 → 1,097,171 |

The 16 cases in `make m2-filter-costs` returned identical results, keys examined and rows fetched. Handler instructions rose by 0.010% to 0.056%. Each of the four early/late membership count and existence calls used 50 additional instructions. An intermediate build that stored a copy of each typed operand in the candidate used 0.76% to 1.10% more instructions on those four calls than the release. The final candidate borrows both the encoded key and the typed operand for one lifetime. The comparison measured instructions only.

## Write and maintenance cleanup after 0.42.1

The control includes the preceding query and aggregate cleanup. Both sides used the same entity roster and release profile. The maintenance control was rebuilt before this pass. The query-measurement and retained-console controls are the candidate artifacts from the preceding comparison.

| Records canister build | Uncompressed Wasm before → after | Change | Code section before → after |
| --- | ---: | ---: | ---: |
| Maintenance | 1,046,493 → 1,044,932 | −1,561 | 986,854 → 985,296 |
| Query measurements | 985,708 → 986,503 | +795 | 927,353 → 928,141 |
| Retained console | 1,157,047 → 1,157,022 | −25 | 1,098,294 → 1,098,295 |

The paired PocketIC run used the two-row `managed_times_survive_copy_rollback_resume_and_cutover` fixture. Cycle balances sampled immediately around the three successful copy calls totaled 24,468,404 before and 24,458,566 after (−0.04%). The incompatible-upgrade refusal cost 7,858,559 cycles on each build. These totals cover copy calls, including resume and completion overhead. Setup, upgrade, validation and publication are outside this measurement.

## Query and aggregate cleanup after 0.42.1

The baseline was `v0.42.1` (`0083be2`). Both builds used the same qualification lockfile, release profile, artifact paths and entity roster. Sizes are linked, uncompressed Wasm bytes before external optimization. `toko-cloc -d 1` counted 14,478 → 14,524 application/library Rust lines in the engine (+46) and 93,831 → 93,877 Rust lines across the two workspaces. The extra lines name query proofs and aggregate data and separate finalization from ranking.

| Records canister build | Wasm before | Wasm after | Change | Code section before → after |
| --- | ---: | ---: | ---: | ---: |
| Query measurements | 984,868 | 985,708 | +840 | 926,411 → 927,353 |
| Retained console | 1,158,707 | 1,157,047 | −1,660 | 1,099,865 → 1,098,294 |

| Matched PocketIC workload | Calls | Handler instruction change | Charged cycle change |
| --- | ---: | --- | --- |
| Sorting | 54 | Median 0.00%, range 0.00% to +0.05% | Median 0.00%, maximum +0.003% |
| Membership and filtering | 16 | Median +0.02%, range −0.02% to +0.40% | Unmeasured |
| Count and distinct-count checkpoint steps with repeated keys | 8 | Unmeasured | Range −0.01% to +0.01% |
| Ranked summaries over 256 entries in 32 groups | 3 | Unmeasured | +0.19% in each case, rounded |

Sorting and filter results, refusals and reported work counters matched. The largest filter increase was the early-hit empty-text count, from 288,618 to 289,759 instructions with two examined keys and zero fetched rows. Descending sum order over all 32 groups cost 12,513,118 → 12,536,546 cycles. The top three by sum cost 12,231,950 → 12,255,442 and the top three by descending key cost 12,130,938 → 12,154,367. The complete results and progress counters agreed in each pair.

For the first three workloads, build `make m2-sort-costs-artifact m2-cli-artifact` and run the paired sorting and filter cases described below and the retained-console driver's `repeated_group_keys_preserve_counts_across_checkpoints`. The separate ranking probe seeded entry IDs 1 through 256, used category `(id - 1) % 32` and amount `id`, and measured the completing resume call. A separate upgrade probe started and checkpointed a field count, summary, minimum, maximum and distinct enumeration on 0.42.1. All five resumed on the candidate with the same results and progress as a 0.42.1-to-0.42.1 control.

## Predicate admission after 0.42.0

The records canister with `query-measurements` linked at **984,868 bytes**, down 6,751 bytes from 991,619. Its Wasm code section fell from 933,063 to 926,411 bytes. Both builds used `make m2-sort-costs-artifact`, the same entity roster and the same working qualification lockfile. The baseline used the engine at `v0.42.0` (`8542d0f`).

| Matched PocketIC calls | Median instruction change | Instruction range | Median charged cycle change | Charged cycle range |
| --- | ---: | ---: | ---: | ---: |
| Sorting, 54 calls | −0.20% | −2.34% to +0.54% | −0.11% | −1.16% to +0.25% |
| Filtering and membership, 16 calls | +0.14% | −0.50% to +1.26% | Unmeasured | Unmeasured |

Results, refusals and reported work counters matched in every pair. Before upgrade, the 512-row descending top-one query with minimum amount 20 fell from 6,957,856 to 6,794,765 instructions. Late-hit membership existence rose from 496,839 to 503,089 instructions with the same five candidates and one row fetch. The sort loop encodes a direct field from the decoded row slot and reads a nested field from its validated parent span.

Run the sorting and filter tests described in the next section with each build's measurement artifact. Pair calls in execution order so repeated queries on opposite sides of the upgrade remain distinct observations.

## Console selector cleanup after 0.41.0

Entity-specific dispatch keeps Entry, Document, DecimalRow and BinaryObject selectors in their own handlers. The host owns presentation, pagination and cancellation. The fixture sends group ordering as an enum. The database still owns query admission, membership probes, extrema and retained-job identity. The durable row and checkpoint encodings are unchanged.

The baseline was `v0.41.0` (`cc546265`). Both builds used the same working qualification lockfile, Rust 1.100.0, `wasm32-unknown-unknown`, and the qualification release profile (size optimization, fat LTO, one codegen unit). Sizes are linked, uncompressed bytes before any external optimizer. Each artifact pair was built at the same path.

| Canister and features | Wasm before | Wasm after | Change | Code section before → after |
| --- | ---: | ---: | ---: | ---: |
| Records, default | 1,070,708 | 951,200 | −119,508 (−11.16%) | 1,014,412 → 895,158 |
| Records, `query-measurements` | 1,111,206 | 991,619 | −119,587 (−10.76%) | 1,052,364 → 933,063 |
| Records, `retained-console` | 1,279,954 | 1,162,797 | −117,157 (−9.15%) | 1,220,023 → 1,103,093 |
| Separate benchmark host, `query-matrix` | 410,923 | 410,923 | 0 | 383,767 → 383,767 |

The savings apply to hosts linking this console dispatcher. The separate benchmark host provides a control for a consumer of the fluent query API. This experiment used a fixed entity roster.

**Installed query costs.** PocketIC ran the same sequences on each build. All 16 filter cases matched exactly in handler instructions, results, examined candidates and fetched rows. Early-hit membership count used 434,161 instructions on both builds with five probes and zero row fetches. Late-hit existence used 496,839 on both with five probes and one row fetch. This suite reports instructions only.

Across 54 paired sorting calls, including refusals and calls after upgrade, the median per-call change was −0.11% in handler instructions and −0.01% in charged update cycles. Instruction changes ranged from −1.50% to +1.09%. Cycle changes ranged from −0.50% to +0.53%. Result and work counters agreed in every pair. Selected calls show both directions.

| Sorting call | Instructions before → after | Charged cycles before → after |
| --- | ---: | ---: |
| Six rows, descending amount, top two | 331,298 → 331,090 | 7,451,758 → 7,451,301 |
| Six rows, mixed-direction order, top three | 353,308 → 351,892 | 7,512,676 → 7,511,070 |
| 512 rows before upgrade, minimum amount 20, descending top one | 6,882,750 → 6,957,856 | 14,003,583 → 14,078,337 |

**Rust LOC.** `toko-cloc -d 1` counted 93,604 → 93,742 across both workspaces (+138). Application/library code grew by 133 lines, comprising +24 in `ic-db` and +109 in `ic-db-cli`. Named probe fields, typed fixture commands and moving the nested async handlers into formatted functions account for the growth. The test category grew by five lines overall, including a 22-line reduction in the records canister. Bench code stayed at 352 lines.

To repeat the comparison, build `make m1-records-artifact m2-sort-costs-artifact m2-cli-artifact` at each revision. Build `ic-db-records-benchmark-canister` with `--features query-matrix` under the same release profile for the control. Use the measured records artifact for the PocketIC driver’s `sorting_reads_complete_input_and_refuses_partial_results_across_upgrade` test with `IC_DB_QUERY_COSTS=1` and its ignored `measured_membership_and_empty_text_return_expected_counts` test. Pair output rows in execution order to retain the pre- and post-upgrade distinction.

## Indexed scans of validated owners

Toko's Weighted Review ranks scored tokens within each type and merges their
fractional ranks across a collection. Its published 4,096-token result measures
the entire handler. The following IC DB experiment isolates indexed listing
costs. [Toko's handler measurements](https://github.com/dragginzgame/toko-new/issues/43)

Matched runs of `make m2-listing-costs` used the same compiler, release profile,
Canic 0.271.0 qualification lock and seeded Document fixture. The baseline used
the 0.32.0 engine. All runs checked the ordered results against SQLite.

| Installed query | Baseline instructions | With repeated parsing removed | With index buffers also reused |
| --- | ---: | ---: | ---: |
| Indexed top 20, 87 candidates | 10,526,583 | 9,976,221 | 9,668,449 |
| Indexed listing, 440 results across 23 pages | 81,565,529 | 78,219,075 | 76,173,530 |
| Primary scan and sort, top 20 | 2,316,545 | 2,316,545 | 2,331,382 |

The uncompressed measurement Wasm sizes were 1,268,893, 1,272,311 and
1,271,864 bytes respectively. Compared with baseline, the final fixture’s
individual writes ranged from 72 fewer to 3,709 more instructions.

A separate qualification build metered each Platform `stable64_read` with
performance counter 0. It subtracted an adjacent back-to-back counter sample
per read. The indexed top 20 made 726 reads, charged approximately 367,161
instructions (3.8% of the uninstrumented total). The 23-page listing made 5,798
reads, charged approximately 11,008,801 instructions (14.5%). These samples
cover the handler from open through result construction. They isolate the raw
read call and its immediate wrapper, excluding B-tree routing and other guest
work. Toko's token layout and ranking code are outside this fixture.

## Qualification cleanup on the 0.38.0 worktree

The control included the pending Canic 0.278.0 and Platform Runtime 0.23.28
updates. Both arms used the same source directory, lockfiles, Rust toolchain
and qualification Wasm release profile. The changes removed the historical
codec and query models and consolidated fixture, CLI and macro code.

| Installed fixture build | Uncompressed Wasm before → after (bytes) | Change | Code section before → after (bytes) | Change |
| --- | ---: | ---: | ---: | ---: |
| Records | 1,185,924 → 1,185,954 | +30 | 1,129,055 → 1,129,085 | +30 |
| Retained console | 1,406,444 → 1,406,474 | +30 | 1,346,730 → 1,346,760 | +30 |
| Query measurements | 1,240,003 → 1,240,033 | +30 | 1,180,555 → 1,180,585 | +30 |
| Maintenance faults | 1,339,276 → 1,337,441 | −1,835 | 1,276,350 → 1,274,583 | −1,767 |

The SQLite-checked listing returned 440 rows over 23 pages in 76,163,770 IC
instructions in both arms. All 15 measured writes matched instruction for
instruction. Migration validation’s first page used 10,415,456 instructions
and 17,770,330 charged cycles in both arms. These measurements cover query,
write and migration work. They do not time the host-side schema macro or
isolate the raw audit endpoint.

Across both workspaces, `toko-cloc` counted 96,383 → 94,037 Rust code lines.
Application/library code fell by 20 lines and tests by 2,326 lines. Benchmark
code stayed at 352 lines.

## Application Wire schemas

The [adapter probe](ic-db-wire-schema-probe/src/main.rs) checks the Serde bytes
of DB values and Canic inspection of endpoint-owned key and cursor fields.
`make m0-contracts` also exercises a generated TypeScript method with Node:
the reply contains a fixed 16-byte key and a bounded cursor. The client
returns the cursor, the handler validates its bytes, and the DB retrieves the
second row. The adapter uses the same sparse frames as the prior typed fields.

For [issue #37](https://github.com/dragginzgame/ic-db/issues/37), an isolated
consumer ran all six inspection and payload tests against the crates.io releases
of IC DB 0.38.0, IC Wire 0.33.1 and Canic 0.278.0.
To run the byte checks compiled for Wasm from the repository root:

```sh
cargo build --manifest-path qualification/Cargo.toml --locked -p ic-db-wire-schema-probe --target wasm32-unknown-unknown --release
node -e 'const m = new WebAssembly.Module(require("node:fs").readFileSync(process.argv[1])); process.exitCode = new WebAssembly.Instance(m).exports.main(0, 0)' qualification/target/wasm32-unknown-unknown/release/ic-db-wire-schema-probe.wasm
```

## Native and Wasm boundaries

| Boundary | Why the target matters |
| --- | --- |
| Schema build and registration | The host build collects declarations through `ctor`. Generated entities use an empty registration macro in Wasm so target code needs neither the linker constructor nor the host registry. |
| Native database fixture | `testing::Fixture` supplies vector-backed memory to the product's native `Database`. On Wasm that handle requires IC stable memory. |
| ULID issuance | IC time, canister identity/version and the management entropy call come from Platform on Wasm. Native issuance needs the system clock and OS entropy. Both call the same generator. |
| Fixture ingress, traps, time and measurements | Platform type-checks fixture dispatch on native and Wasm. A measured request requires the installed IC instruction meter; the native decoder reports that the meter is unavailable. Installed dispatch supplies the instruction meter to measured handlers and captures message time for retained console jobs. Native tests call database operations directly, supply fixed job timestamps and panic on traps. Its private handlers have no generated IC entrypoints on native, which accounts for the target-specific dead-code lint expectation. |
| Mixed-lifecycle endpoints | Canic 0.292.0 type-checks the mounted inspection, query and write handlers and their caller guard on native builds. PocketIC supplies the caller and instruction meter during installed execution. |

## External simulator ownership (0.19)

The native driver uses PocketIC 16.1.0 through Testkit 0.111.0 with default
features disabled. It requires
`IC_TESTKIT_POCKET_IC_URL`, borrows the upstream async client on the caller's Tokio
runtime and explicitly attempts instance deletion. It has no binary discovery,
download, server startup or private session wrapper. Creation/request waits are
bounded to 30 seconds; timeout/cancellation can leave remote effects. Upstream
async `drop` is best-effort, not proof of successful deletion.

`make m0-setup` explicitly prepares an optimized release-profile build of the
released `ic-testkit-server` 0.111.0 CLI
and authenticates the server assets on Linux x86-64 and Apple Silicon. This retained executable is a development
bootstrap outside the Cargo driver graph; the lightweight library selects only
the upstream client, not Testkit's optional server manager.
Assets now live in `.tools/testkit-server`. Setup and every owned command get a
fresh directory under `target/evidence/testkit` for bounded process diagnostics;
the runner uses the launcher's maximum one-hour total command budget. Preparation
is still explicit; inherited server endpoints remain externally owned.

The 0.109.0 adoption passed focused Clippy, endpoint refusal/instance deletion,
both live-page Wasm witnesses, terminal interaction and the 90-second idle test.
Those six tests used Storage 0.74.1 artifacts. Their logs are in `target/evidence/testkit/adoption-109-{tests,console}.log`.

The 0.110.0 adoption (2026-11-17) keeps PocketIC 16.1.0 and the default-feature-free
client; its external launcher now selects Host Process 0.81.0. Both locked Cargo
graphs, snapshot admission and focused driver Clippy pass. The new launcher
passes endpoint refusal, instance deletion, the retained rollback/Keep-upgrade
witness and both terminal tests, including 90 seconds idle without keepalive.
`make db` rebuilt and installed the client; `db count Document` returned one row
and its query-call footer. Launcher receipts report no abandoned instances or
cleanup errors. Logs are `target/evidence/testkit/adoption-110-{tests,console,installed-cli}.log`;
setup, installation and the 63 passing release-adapter assertions use the same
prefix. Those launcher checks used the historical OP artifacts.

[The command runner](../scripts/with-pocketic.sh) checks that
prepared selection, then delegates process ownership to it. Existing Make probes
use this runner. Standalone `db` re-enters itself through the same runner before
creating its Tokio runtime; `--help` and argument refusal need no server. A supplied
endpoint is borrowed without starting or stopping its server. No path downloads
or provisions missing tools implicitly.

This adapts IC Tooling's `qualification/db/external-session.patch`, inspected at
local HEAD `89d94189e2efb0ea8e8a1eb39f56a816a68339fd` (patch SHA-256
`435e460d1d1bf3a3def18e8d394456d6abd3c3a7363205a3bff9cc968cb340c5`).
IC DB keeps its current callers, stop/upgrade/start policy and independent
rollback assertions. No IcyDB source or product storage representation changes.

Focused checks cover missing/malformed endpoint refusal with an unusable binary
selected, the nine rollback modes, endpoint/callback rollback, count reads across
upgrade and standalone CLI startup. All driver targets compile and pass Clippy.
Independent `/instances` observations show one instance marked `Deleted` while
the external server remains reachable, including after CLI setup refuses an
incompatible fixture (missing `decimal_batch`). Receipts are retained locally under
`target/evidence/external-server/`. This proves that run's deletion, not cleanup
after every panic/cancellation. The command owner shuts down its server on exit.

The 0.19 migration removed Testkit 0.106.0, Platform facade 0.33.7 and legacy Host
FS/Process dependencies. Old Types 0.20.4 remains only under frozen IcyDB; Runtime
0.22.5 remains under Storage/frozen IcyDB for raw IC imports. Historical performance
receipts keep their original graphs and are not claimed as remeasured here.

The pending 0.22.1 boundary correction selects Testkit 0.108.0's original-client
export. Its only selected dependency is PocketIC 16.1.0; managed-server, CLI and
held-reply features remain disabled. Existing endpoint admission, deadlines,
caller-owned runtime and explicit deletion remain unchanged. This changes the
dependency owner, not the simulator implementation or its transitive dependencies.
The historical 0.22.1 client used Agent 0.49.3 for signed inspection. Canic now owns the client and uses Platform for signed queries.
Focused requalification passes all 11 native CLI tests, missing/malformed endpoint
refusal, explicit instance release, the nine Wasm rollback modes and the real
Canic HTTP inspection/listing journey across upgrade and closed admission. All
driver targets pass strict Clippy; formatting and local documentation links pass.
The retained receipt is `target/evidence/external-server/testkit-0.108-boundary.log`.
These checks use the existing prepared simulator and producer Wasm artifacts;
they do not rebuild or requalify the complete product or establish Agent removal.

```sh
make m0-setup
make m0-rollback
make db
db count Entry
```

For direct Wasm-test invocations, prefix Cargo with
`bash scripts/with-pocketic.sh`; pure native contract tests need no simulator.

The 0.20 startup investigation timed the installed CLI separately from database
execution: 9.51 s to the session-ready banner versus 0.90–2.01 ms for three
subsequent counts in one session. The debug launcher spent 5.69 s authenticating
and decompressing the PocketIC bundle. The same 0.106.0 source built with the
release profile spent 0.37 s on that check and 0.75 s on check/start/stop with an
empty child command. Toko Tooling's release-launcher admission took another
2.84 s. Installed `db count Document` then took 4.09 s end to end versus the
earlier 9.52 s standalone invocation. These are local wall-clock startup observations, not IC performance
results. Both setup and command admission now select the release profile;
archive/executable/version validation and command-scoped ownership remain intact.

The M1 `EnumRow` fixture now indexes the all-unit `Lifecycle` type through
`state,id` and sparse unique `previous`. Its focused Wasm witness checks reads,
replacement cleanup, no-ops, invalid ordinals, whole-message rollback and upgrade.
Native `enum_indexes` tests independently inspect literal keys, exercise swaps,
refuse wrong enum definitions and corrupt rows/indexes, and distinguish absence.
Payload-enum indexes remain unsupported, including optional fields selecting a
unit variant; a compile-fail witness covers the generated boundary.

`db schema ENTITY` selects one exact declared entity name. The fixture projects
its admitted fields/indexes and transitive named types; the CLI owns all tables.
References carry target names so selecting one entity does not require rendering
its targets. Recursive types appear once. Console checks cover scalar, enum,
record/list/map recursion, cross-entity references and unknown-name refusal.

`EnumCollectionsRow` adds bounded unit-enum sets and enum-keyed maps. Native
literal-byte tests check order, malformed ordinals, duplicates, reversed entries,
transitive key metadata and shared node exhaustion, including borrowed inspection
before deletion. The focused `enum_collections` Wasm test checks persistence,
no-op/refusal invariance, whole-message rollback, upgrade, replacement and deletion.
Inspect this fixture with `db schema EnumCollectionsRow`.

`db count Entry`, `db count Document` and `db count DecimalRow` read the existing
typed maintained counts (6, 1 and 3 after CLI seeding). Filtering remains
`db query Entry --select count --category 1` (3). The count command refuses
filters/limits and missing or unsupported entity names. The focused CLI and rollback driver
tests selected by `console_counts_` check CLI rendering/admission and direct
endpoint calls before/after upgrade, including the unseeded empty DecimalRow
entity and byte-for-byte unchanged backing. No product count implementation or
durable representation is added. After building the fixture:

```sh
make m2-cli-artifact
IC_DB_M1_RECORDS_WASM="$PWD/qualification/target/evidence/m2/console.wasm" \
bash scripts/with-pocketic.sh cargo test --locked -p ic-db-cli --test console console_counts_
IC_DB_M1_RECORDS_WASM="$PWD/qualification/target/evidence/m2/console.wasm" \
bash scripts/with-pocketic.sh cargo test --locked --manifest-path qualification/Cargo.toml \
  -p ic-db-m0-rollback-driver --test records console_counts_
```

## Platform adoption (0.19)

On 2026-11-16 the product adopted Platform Types 0.21.1; all seven private Wasm
hosts adopted Runtime/macros/guard 0.23.12. Each export declares its guard, codecs,
request bound and non-returning error policy. The private transport retains its
existing Wire frames and installs an explicit IC-trapping panic hook. Product
schema declarations, durable codecs and stored formats do not change.

The local driver uses Testkit's stop → upgrade → start operations, including
restart after a refused upgrade so the preserved predecessor remains inspectable.
It adds no retry, reset or migration policy. Storage 0.74.1 and frozen IcyDB retain
Runtime 0.22.5 for raw IC imports; Testkit retains its independent older native
Platform facade/types. Only the new Runtime guard owns the Wasm executor. The
separate Canic checkout and its pinned integration cohort are not updated here.

Focused checks passed with Rust 1.100.0: 23 native Account/scalar-key tests,
all-feature Wasm checks/Clippy for the seven hosts and transport, native driver
test compilation and selected Clippy, installed endpoint admission/reply rollback,
Account/Principal primary keys, instruction exhaustion, all 137 backing-write
trap positions, growth refusal and identified maintenance/cancellation/reopen.
Safe failure and subsequent progress are checked separately. These are correctness
checks; the comparison measurements below retain their original supplier cohorts.
The parked prefix-count patch also uses the new hooks; applying it to a disposable
source copy and checking its count-comparison Wasm host passes. Its historical
performance measurements were not rerun for this adoption.

The cross-runtime `platform_upgrade` test installs the predecessor built with
Runtime 0.22.5 and Types 0.20.4, writes identity records, then upgrades to the new
cohort. It checks identical backing bytes and responses, canonical default-account
uniqueness, rollback of a later write and a successful new write. It requires both
artifacts explicitly; rebuilding both with the current lock is not this test.
The local receipt in `target/evidence/platform-upgrade/` has SHA-256 identities:

| Input | SHA-256 |
| --- | --- |
| `previous.wasm` | `ea7b7ca8bbd169e49a45451ad242348fd8ce7afc6de27a0af4a18cb48ef2cae1` |
| `current.wasm` | `d5a0807855ae98cf04b00de881f37d0e9de0ada263a18e226b791ee0f601cc45` |
| Product lock | `362ec29fb46bf3a3a1dd01946b7a53d1acde5256bd8fbcde7687b6073740ebf9` |
| Qualification lock | `5c7ccec75858e63a7f3e0acd51fe4e321291d33e968c9088404929f366f20048` |

With those retained local artifacts and the prepared PocketIC server:

```sh
IC_DB_PREVIOUS_PLATFORM_WASM="$PWD/qualification/target/evidence/platform-upgrade/previous.wasm" \
IC_DB_M1_RECORDS_WASM="$PWD/qualification/target/evidence/platform-upgrade/current.wasm" \
bash scripts/with-pocketic.sh cargo test --locked --manifest-path qualification/Cargo.toml \
  -p ic-db-m0-rollback-driver --test platform_upgrade
```

### Platform patch refresh (0.19)

The next published patch selection is Types 0.21.2 and Runtime/macros/guard
0.23.13, applied to both maintained workspaces. The source comparison against
0.21.1/0.23.12 finds unchanged Types, macros and guard source. Runtime adds raw
stable-memory/cycle operations; existing executor/endpoint code is unchanged.
IC DB does not adopt those raw operations: Storage still owns backing access.
The product lock now resolves `thiserror` 2.0.21 after Types relaxes its exact pin;
the independent qualification graph retains its supplier-constrained 2.0.18.

Focused checks cover the 23 Account/scalar-key tests and the two installed
endpoint admission/reply/callback rollback tests. Earlier cross-runtime artifact
hashes and maintenance receipts above remain historical evidence, not artifacts
rebuilt for this patch. No schema, durable-codec or stored-format change.

At this patch's initial qualification, older transitive selections included:

- Latest published Storage 0.74.1 requires Runtime `^0.22.0` with `ic0`; the
  frozen IcyDB graph also uses this raw-import generation. Revisit when Storage
  publishes support for the new raw API; do not replace its allocator here.
- Testkit 0.106.0 requires native Platform `^0.33.3` and Types `^0.20.4`, resolving
  to 0.33.7/0.20.4. New Testkit 0.107.1 removes `pic::PocketIcStartupConfig`,
  `PocketIcInstance` and `server_assets` used by our local driver/setup commands.
  It was not a drop-in update. The subsequent [external-session migration](#external-simulator-ownership-019)
  removes this Testkit/facade graph; its historical types did not cross into
  product codecs or the Wasm executor.

All direct Platform uses select the current published versions. The new facade
0.34.6 is not a direct dependency and is not added merely to change the lock graph.
The frozen IcyDB source/revision and sibling Canic integration are unchanged.

### Query cleanup on the 0.35.0 worktree

Two runs of `make m2-query-growth` compared the working tree immediately before
and after the query and fixture cleanup on the 0.34.2 base. Each entity held
eight three-column Nat64 rows. The fluent queries fetched a two-row first page.
Sizes below are uncompressed bytes.

| Fixture | Before Wasm | After Wasm | Before code section | After code section |
| --- | ---: | ---: | ---: | ---: |
| One entity, eight query shapes | 364,387 | 363,420 | 339,253 | 338,286 |
| Eight entities, eight shapes | 393,436 | 392,431 | 367,851 | 366,846 |
| 32 entities, eight shapes | 499,079 | 497,874 | 472,161 | 470,956 |
| Local retained console | 1,421,053 | 1,420,197 | 1,360,366 | 1,359,510 |

Across the 11 growth builds, Wasm shrank by 964–1,205 bytes. The eight-shape
slope from eight to 32 entities fell from 4,402 to 4,393 bytes per added entity.
Warm fluent work fell by 26–671 instructions per call across all measured
builds, with the same absolute reduction in charged cycles. On the 32-entity
fixture, the two-term OR used 671 fewer instructions, descending amount order
used 573 fewer, and filtering by category in ID order saved 26. The direct
read and sampled inserts had identical work and cycle counts in that fixture.
These measurements cover execution and charging on PocketIC. Application
latency and larger row populations were outside this comparison.

### Fixed integer comparisons and cursor encoding on the 0.35.0 worktree

The next cleanup used the preceding worktree as its baseline. Both runs of
`make m2-query-growth` included the same additional one-entity fixture,
`planner-probes`, alongside the 11 existing builds. Each entity held eight
Nat64 rows. Mode 18 fetched two rows and encoded and decoded its continuation.
Mode 19 queried IDs in `[3, 45]` with the additional condition `id < 45`.
The driver checked the returned rows against its tuple oracle.

| Warm operation | Before work instructions | After | Before charged cycles | After |
| --- | ---: | ---: | ---: | ---: |
| Query with cursor round trip | 90,555 | 90,032 | 7,267,200 | 7,266,677 |
| Fixed integer comparison | 137,460 | 125,194 | 7,312,938 | 7,300,672 |

The existing fluent queries used 0–94 additional work instructions per warm call,
with an equal increase in charged cycles. The four direct-operation builds had
identical Wasm sizes. The seven existing fluent builds grew by 726–738 bytes.
The 32-entity, eight-shape build grew from 497,874 to 498,612 uncompressed
bytes and from 470,956 to 471,693 code-section bytes. The eight-entity build
also grew by 738 bytes, keeping the 8-to-32 slope at 4,393 bytes per entity.
The retained console grew from 1,420,197 to 1,420,950 bytes, including a code
section increase from 1,359,510 to 1,360,314 bytes.

### Wasm size snapshot (0.26.3 worktree)

Uncompressed release builds for `wasm32-unknown-unknown`, using the locked
qualification workspace on Rust 1.100.0. Each row selects the same benchmark
feature on the records host and the frozen IcyDB host (`6d421e3`). These are
linked canister sizes for the reachable workload. This pass measured artifacts
only; earlier receipts cover execution.

| Benchmark feature | IC DB bytes | Frozen IcyDB bytes | Reduction |
| --- | ---: | ---: | ---: |
| Scalar records (default) | 268,224 | 3,092,380 | 91.3% |
| `aggregate-comparison` | 346,807 | 3,267,278 | 89.4% |
| `query-matrix` | 370,432 | 3,297,679 | 88.8% |

The aggregate host built from the `v0.26.2` source tag is 348,908 bytes on the
same toolchain. The 0.26.3 worktree saves 2,101 bytes on that host.

The entity-growth canister uses one endpoint and the `retained-host` feature.
Fluent variants also enable `fluent-shapes` (eight shapes per entity).
Sizes include generated codecs, schema information and reachable typed operations.

| Reachable operations | 1 entity | 8 entities | 32 entities | Bytes per added entity, 1–8 | Bytes per added entity, 8–32 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Direct | 267,563 | 285,393 | 349,556 | 2,547 | 2,673 |
| Direct and fluent | 317,671 | 346,797 | 454,719 | 4,161 | 4,497 |

The fluent slope exceeds the roughly 4 KB comparison ceiling, especially at
32 entities. The roughly 2 KB objective and a matched legacy per-entity build
remain open. These controlled fixtures do not measure a production schema or
the optional logging and metrics integrations.

### Wasm size snapshot (0.26.7 worktree)

The full records qualification canister measured **1,194,506 raw Wasm bytes**,
up 16,588 bytes (1.41%) from 1,177,918 at `v0.26.6`. Both builds used
Rust 1.100.0 and their locked qualification release profiles. The tag build
remapped its temporary checkout path to the worktree path for embedded source
locations. The total includes the qualification Wire update and all reachable
fixture operations.

| Retained-host fixture | 1 entity | 8 entities | 32 entities | Bytes per added entity, 1–8 | Bytes per added entity, 8–32 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Direct, 0.26.7 worktree | 270,932 | 288,702 | 352,866 | 2,539 | 2,674 |
| Direct and eight fluent shapes, `v0.26.6` | 320,755 | 350,052 | 457,986 | 4,185 | 4,497 |
| Direct and eight fluent shapes, 0.26.7 worktree | 326,509 | 355,848 | 463,749 | 4,191 | 4,496 |

The eight-shape fixture grew by 5,754 to 5,796 bytes across the three entity
counts. At 8–32 entities, the per-entity fluent slope still exceeds the roughly
4 KB comparison ceiling. Both `make m1-entity-growth` and `make m2-query-growth`
passed their installed PocketIC checks. The additional 32-entity fluent build
used `retained-host,fluent-shapes,entities-32` for artifact sizing only.

## Standalone endpoint hooks

The first M2 fluent-read probe is selected separately:

```sh
make m2-queries
make m2-jobs
make m2-fluent-workload
make m2-keyset-workload
make m2-aggregate-workload
make m2-count-workload
make m2-count-profile
```

`make m2-sort-costs` selects the sorting oracle with a measurement-only update
wrapper; see the [bounded sorting receipt](#bounded-sorting-execution-envelope-018).

It exercises exact scalar filters, primary/index-prefix traversal, reverse order,
empty sparse pages, byte-limit retry, oversized-row refusal, cursor identity and
unchanged-schema upgrade. Native tests additionally cover duplicate secondary keys,
live key updates, deleted cursor rows and corruption hidden behind rejecting filters.
The Wasm probe advances virtual time before upgrade because its preceding query
calls do not drain the IC install-code rate limit. No production setting is changed.
Bounded `filter_any` clauses add OR alternatives within the same eight-comparison
budget, with AND between clauses. Native boolean oracles cover overlapping matches,
absence, all-operand admission, safe ordering/index choice, DISTINCT and aggregate
composition. Retained counts reject changed boolean structure without altering
progress and resume after reopen. The `fluent_any` Wasm witness covers sparse and
byte-limited pages in both directions, an explicit category prefix, query binding
and unchanged backing when conjunction cursors resume after a same-code upgrade.
The historical 0.14 cross-version run used pre-OR console artifact SHA-256
`6fa69b9b9cec75a36b7825d54754539a8686fa5d96bbe1e5d7621c63b69c62b2`.
Membership qualification checks exact optional equality, duplicate members,
empty/oversized lists, hidden invalid operands and cross-method cursor/job identity.
The Wasm witness pages duplicate-containing membership lists in both directions,
applies an explicit index prefix, refuses changed members, and resumes unchanged
cursors after upgrade without changing stable bytes.
Exclusion-list native qualification checks `filter_not_in` against an independent
optional-value oracle, both paging directions, invalid/empty/oversized lists and
the shared term budget. Cursors and retained counts resume through equivalent
ordinary inequality chains. This builder-only addition introduces no new Wasm
execution branch or checkpoint format.
Text-prefix qualification compares `Comparison::StartsWith` against Rust's
`str::starts_with`, including empty/absent text, embedded NUL, case differences
and canonically different Unicode strings. Native cases cover ordered pages,
DISTINCT, OR composition, completed text groups and retained input/group bindings
across reopen. The Wasm witness checks sparse pages, byte refusal, operand bounds,
cursor identity and upgrade with unchanged stable bytes. It qualifies residual
matching, not prefix-based index seeks.
Projection checks reuse named records, cover optional/nested output, exact
transitive type admission, unselected corruption and projected-byte retries. The
Wasm probe resumes a projected cursor after upgrade, rejects it for entity output,
and compares full decoding against ID-only projection over a 1024-byte blob row.

In the 0.26.7 worktree, a temporary PocketIC comparison added a one-byte
`EndsWith` filter to that lookup. The stored payload was 1,024 copies of
`0x07` and the literal was `0x07`. With the same fixture and predicate loop,
comparing borrowed bytes reduced full-row query instructions from 162,256 to
111,269 and ID-only projection instructions from 162,096 to 110,622. The
two numeric control queries increased by 73 and 213 instructions respectively.
The counter covered query construction and execution after opening the database.
The standard fixture retains its original lookup for historical comparisons.

The local CLI adapter now uses these fluent operations for Entry, Document and DecimalRow;
`make m2-cli` separately checks its installed-layout command surface.

Automatic ordering adds full-sort native oracles with duplicate values, fixed
index components, both directions, rejected incomplete paths and cursor binding.
The Wasm witness orders by category plus the implicit primary key, narrows a
category equality to its index prefix and resumes that selected path after upgrade.
No input-prefix sort or statistics-based planner is qualified.

Ordered DISTINCT adds an independent tuple-set oracle, duplicate-only pages,
optional values, fixed prefixes, reverse traversal, byte retries and deleted
cursor rows. Filters on projected/fixed-prefix fields cover all six comparisons,
absence, contradictory prefixes and empty pages. The native residual-filter witness visits 40 indexed classes in both directions
with one candidate per page and transports each cursor between calls. The Wasm probe resumes filtered
and unfiltered DISTINCT cursors after upgrade and scans duplicate pages to
completion without changing backing bytes. There is no durable seen-set.

Retained DISTINCT enumeration uses the shared job checkpoint and completed-page
machinery. The native fixture scans 521 rows once, reopens during accumulation,
then returns 255 scattered values, including absence, in canonical key order.
Separate witnesses exhaust the one-byte key count and the 16 KiB frame, check
backing preservation, and exercise invalidation, cancellation and a smaller retry.
The installed console fixture enumerates 40 values from 80 rows and upgrades
after returning the first 33. Its next cursor resumes the same completed job.
Run `make m2-cli` for the installed path or try
`db aggregate Entry --select distinct:amount --work 2 --page-size 2` locally.

#### Ordered DISTINCT release compatibility

The release-boundary probe installs a retained-console Wasm built from tag
`v0.24.4`, starts two default-order DISTINCT jobs, and upgrades the same
canister to the 0.25.0 candidate. One job has scanned two of six rows. The
other has returned two keys and issued a page cursor. After upgrade the first
returns all six canonical keys and the saved cursor returns the final four.
Each call uses its fixture version's Wire request shape.

The [historical driver](https://github.com/dragginzgame/ic-db/blob/v0.25.0/qualification/ic-db-m0-rollback-driver/tests/console_aggregates.rs) records the original cursor-compatibility contract.

For the current boundary, set `IC_DB_V0331_CONSOLE_WASM` to the retained-console Wasm built at `v0.33.1`. The upgraded fixture resumes an unfinished job and reopens the first page of a completed job. Both issue a current cursor for the second page.

```sh
make m2-cli-artifact
IC_DB_M1_RECORDS_WASM="$PWD/qualification/target/evidence/m2/console.wasm" \
  bash scripts/with-pocketic.sh cargo test --locked --manifest-path qualification/Cargo.toml \
  -p ic-db-m0-rollback-driver --test console_aggregates \
  distinct_jobs_resume_from_v0331_with_fresh_page_cursors -- --ignored --exact
```

#### Shared aggregate execution measurements

The 0.33.1 control and cleanup candidate ran the same installed filter and retained-job fixtures with the same qualification lock. Uncompressed filter Wasm fell from 1,250,253 to 1,248,929 bytes. All 16 filter cases returned identical results and work counts. Thirteen instruction counts matched, empty-text count saved two instructions, and the early and late membership existence checks each added 64.

Retained-job Wasm fell from 1,338,294 to 1,336,673 bytes. Each scalar operation started twice on a separate freshly installed canister per operation and build. Whole-update cycle differences were the same on both starts. Sum added 125 cycles, average added 123, and minimum and maximum each added 101, against approximately 7.63 million cycles per start. These module sizes include the qualification endpoint changes.

#### Retained DISTINCT cycle measurements

The 0.25.0 fixture measures the second single-key page of a completed
first-occurrence job. Each input row has a distinct Nat64 amount equal to its
ID. Every measured update resumes at offset one, returns amount 2 and leaves
the job sequence and examined-row count unchanged. Two fresh PocketIC runs
of `make m2-cli`'s `completed_distinct_single_key_page_cost_by_cardinality`
case gave the same baseline balance deltas. The second column of measurements
uses single-pass comparison-key decoding during checkpoint restore.

| Saved keys | Baseline update cycles | Single-pass update cycles |
| ---: | ---: | ---: |
| 8 | 7,915,497 | 7,910,381 |
| 32 | 8,090,254 | 8,069,754 |
| 128 | 8,952,064 | 8,870,028 |
| 255 | 10,427,427 | 10,263,984 |

These totals include endpoint and storage work. Each call validates the whole
saved checkpoint and reconstructs encounter order; the balance delta does
not isolate the cost of either operation. Wider projections can reach the
16 KiB frame bound sooner.

The same fixture also measures the preceding update, which scans all rows,
saves the completed checkpoint and returns the first key. Each row introduces
a new group. With a single tree lookup for group insertion, the matched
PocketIC updates cost:

| New keys | Before (cycles) | Single lookup (cycles) |
| ---: | ---: | ---: |
| 8 | 8,218,258 | 8,210,097 |
| 32 | 8,778,108 | 8,704,299 |
| 128 | 11,278,371 | 10,785,732 |
| 255 | 15,066,771 | 13,923,490 |

Job creation and fixture population occur before both measurements.
The repeated-key fixture alternates two categories across 256 rows. Each category
contains 32 distinct Nat64 amounts repeated four times. Both queries examine 128
rows per step. The second step restores the checkpoint, sees only previously
seen amounts and returns both groups. Each group has 128 rows and 32 distinct
amounts. The measured updates include transport and checkpoint work.

| Reducer | Step | Recount key bytes (cycles) | Track key bytes on insertion (cycles) | Single set lookup (cycles) |
| --- | --- | ---: | ---: | ---: |
| Group count (control) | First | 10,023,258 | 10,019,418 | 10,019,418 |
| Group count (control) | Second | 10,025,218 | 10,021,318 | 10,021,318 |
| Group distinct count | First | 11,397,453 | 10,693,989 | 10,550,243 |
| Group distinct count | Second | 11,553,263 | 10,758,751 | 10,759,775 |

Run `make m2-cli` to reproduce the installed fixture. The byte total uses the
allocated capacities of the live keys and is recomputed when restoring them.

The local 0.24.3 retained-console builds before and after direct DISTINCT
page selection used the same 80-row fixture, 17-candidate steps and 11-row
pages. PocketIC balance deltas measure the complete update, including transport
and checkpoint handling. These are individual matched observations.

| Completed output | Prior cycles | Direct selection cycles |
| --- | ---: | ---: |
| First 11 keys, including the last input step | 8,653,632 | 8,614,399 |
| Next 11 keys, warm | 8,345,337 | 8,317,566 |
| Following 11 keys, warm | 8,343,133 | 8,332,230 |
| Final 7 keys after upgrade | 9,565,694 | 9,561,662 |

Total uncompressed fixture Wasm went from 1,390,830 to 1,387,427 bytes;
its code section went from 1,330,462 to 1,327,061 bytes. The page reader still
restores and validates the full bounded checkpoint on every call. It takes
the selected keys directly from their canonical order and shares the selection
code across typed outputs. Instruction counts were not measured here.

Exact synchronous counts and grouped counts reuse this probe. Native cases cover
independent tuple-count oracles, interleaved groups, absence, empty input, output
limits after full counting, decimal equality across grouping/filter/index access,
corruption and separate work/cardinality/key/state/output refusals. The Wasm probe
checks counts and limited grouped output before and after upgrade, refuses
incomplete work and undersized output, and verifies unchanged backing bytes.
Present-field and distinct tuple counts share this coverage: absence versus
present empty blobs/lists, zero-count groups, independent output limits, unknown
fields on empty input and noncontiguous duplicate tuples. Wasm checks optional
note and grouped field counts, then distinct category counts across reopen.
This is not qualification of resumable jobs, arithmetic reducers or all type pairs.

Scalar and grouped distinct counts now share a bounded comparison-key set. Native
cases cover absent/multi-field tuples, projection overlap, Decimal equality, 32
distinct values per group, duplicate acceptance at capacity and shared byte/key
refusal before output selection. Scalar counting retains no projected records.
The Wasm probe repeats grouped distinct counts after upgrade and checks that an
absent note contributes one distinct tuple. The CLI selectors are
`category,distinct-count:amount`, `category,distinct-count:category` and
`entry_id,distinct-count:note`; all execute through the fluent engine.

In the 0.26.3 worktree, a scalar DISTINCT job scanning 93 rows (32 different
categories) used 2,154,580 instructions, down from 2,275,467 in the preceding
group-key build. Restoring and finishing it after upgrade used 934,430, down
from 1,023,725. The first 512-row grouped DISTINCT step in the job-capacity
fixture fell from 11,470,703 to 10,681,410 instructions. These calls include job
handling. The job fixture grew by 244 raw Wasm bytes. A scalar DISTINCT job
started under the `v0.26.2` fixture resumed under the new reducer. The older
scalar-DISTINCT predecessor predates the current Storage directory format and
refused admission before its checkpoint could be exercised. A grouped native witness retains 43 distinct 3,002-byte
keys across two groups; a 44th exceeds the shared 128 KiB state allowance.

Synchronous minima/maxima use the same query probe: exact single-field projection,
absence versus zero, empty input, decimal ordering, owned text winners and final
output admission after scanning. Work/key exhaustion, malformed source rows and
unsupported shapes refuse. Wasm checks Entry amounts and Document absence/zero,
then repeats maximum after upgrade and verifies unchanged backing bytes.
Grouped extrema add independent per-key minima/maxima oracles, absent keys,
all-absent groups, overlapping projections, and growth/release of winning text.
They share the count grouping budget: result limits cannot bypass group or state
caps. Wasm repeats grouped maxima after upgrade and distinguishes absent grouped
notes from zero priorities; the CLI displays both through ordinary result mapping.
Completed-group selection adds input/group-filter composition, exact operands,
aggregate ties, absent-value ordering and output limits after sorting. Refused
modifiers on scalar/row terminals and work/state caps remain covered. Wasm
repeats selected group output across upgrade with unchanged backing bytes.
The installed CLI exposes inclusive `--group-min VALUE`/`--group-max VALUE`
bounds and `--group-order key|key-desc|asc|desc`;
these construct fluent operations, without client-side filtering or sorting.

Scalar integer sums add every supported integer width, explicit same-family
widening, signed cancellation at the i128 boundaries, final result overflow and
U256 accumulator overflow. Empty/all-absent input differs from present zero;
unsupported result shapes refuse before scanning. The Wasm fixture returns 213
for Entry amounts, repeats after upgrade, then checks a widened total beyond
u64 after explicit fixture writes. Queries leave backing unchanged. The CLI adds
`sum:amount`, `sum:priority` and `sum:score`, with 128-bit result records.
Grouped sums add `category,sum:amount` and `entry_id,sum:priority|sum:score`
selectors. Native coverage checks exact result-typed group predicates, absent/zero,
stable ties, signed cancellation, excluded-group overflow and finalization-state
refusal before output selection. Wasm repeats group totals/filtering after upgrade
and checks widened per-group totals beyond u64. The CLI filters/orders through
fluent calls and only formats returned `GroupValue` records.

Decimal sums reuse the exact sum reducer at the source's declared scale. Native
coverage adds exact cents and 28-place precision, optional/zero groups, rescaling
refusal, signed cancellation and fixed-scale overflow in excluded groups. The
separate Wasm Decimal probe writes known values through `decimal_batch`, checks
scalar/grouped output across upgrade, then checks cancellation and overflow with
unchanged stable bytes. CLI setup seeds three local DecimalRow samples through
that same private endpoint; ordinary canister initialization remains unchanged.
`sum:value`, `sum:maybe` and their `zone,` grouped forms use fluent queries.
This does not qualify float arithmetic or resumable jobs.

Integer/Decimal averages use the declared result scale and round once with ties
to even. Native witnesses cover every integer width, repeating fractions through
28 places, signed ties, absent/zero groups, filtering after rounding and overflow
after division. A U256 input outside i128 still produces a fitting Decimal average
when divided by its present count. Wasm repeats averages after upgrade, checks
positive/negative ties and a valid average with an overflowing sum, and compares
stable bytes around queries. CLI demos use `avg:amount`/`category,avg:amount` for
Entry and `avg:value`/`avg:maybe` with optional `zone,` grouping for DecimalRow.
The console also compares synchronous and retained `zone,summary:value` and
`zone,summary:maybe` results. The seeded zone has three present values totaling
3 and no present optional values. An inclusive sum bound of 3.01 excludes the
first group, and a count bound of zero keeps the all-absent group.

The blob witness returns identical IDs with 1,037 encoded bytes for full entities
versus 8 for projected records. Its measured execution after opening is 74,795
versus 74,464 instructions. This is selective materialization, not partial storage
I/O. Both paths validate all input bytes. The complete fixture grows by 9,871 total
and 9,406 code bytes, including two new endpoints and their output codecs; this
does not isolate executor or per-output-type growth. Projection-increment fixture SHA-256:
`fcd716b40d9a7858d75bad7898476517addf419554399dc8aa08f22719a29225`.

The earlier scalar benchmark isolates shared-code overhead, with fluent execution
unreachable: 224,548 total/203,915 code bytes, SHA-256
`091b9f0f02c298036443c8b383b8e64fe83342de2bf719187296fb48506c4c54`.
Projection support adds 14 total/code bytes; hit/miss use 471,728/477,249 instructions
(-1 each), direct listing 771,661 (-1), and read/modify/replace 828,622 (+25,
about 0.003%) with 7,842,397 cycles (+25).
The shared borrowed reader fills its bounded field view in place; a temporary
copy found during measurement was removed. These costs remain below the matched
IcyDB ceilings. The [0.18 refresh](#scalar-comparison-refresh-018) records the
current scalar measurements. No direct-to-fluent performance parity is claimed.

All seven canister hosts use Platform's explicit `guard`, `decode`, `encode`,
`max_bytes` and `on_error` hooks with the [fixed fixture codecs](ic-db-qualification-transport/src/lib.rs), shared
through one private qualification crate with ordinary Cargo dependencies. No Canic or
Wire Endpoint dependency is needed. The [standalone example](ic-db-m0-rollback-canister/src/entrypoints.rs)
is executable qualification, not a new product API or endpoint framework.
Platform owns execution and reply. The standalone codec checks the nine-byte
method and direction header before Platform copies the request. Each complete
frame has a 65,536-byte limit. Postcard decodes the fixed, nonrecursive request or reply type. Trailing bytes are refused, including on unit requests.
The previous Wire allocation and node meters were specific to its positional codec.

```sh
make m0-endpoints
```

The installed probe checks guard refusal, malformed/truncated/trailing frames,
wrong identities/directions and oversized ingress before writes. A reply-encoding
trap reverts synchronous rows, indexes and allocator changes. After an outgoing
call, it reverts callback writes while preserving the first execution's writes.
Valid calls return one correctly framed result. These controls remain separate
from the two matched benchmark hosts. Both benchmark hosts use the same hooks;
transport-cost changes are harness changes, not database improvements.
The migration for [IC DB issue #1](https://github.com/dragginzgame/ic-db/issues/1)
was delivered in [d6991db](https://github.com/dragginzgame/ic-db/commit/d6991db7f2a72532acb2d6aa9a491b8871432051).
The 2026-11-16 acceptance review matched all 82 pre-migration endpoint names,
kinds and protocol IDs across the six hosts to their current Platform hooks.
No Endpoint dependency remains in the selected graph; both benchmark hosts
share the same transport owner. The focused endpoint probe passed both request
admission and synchronous/callback reply-rollback tests again. Existing 0.17
release evidence covers the installed rollback, aggregation, capacity, records
and maintenance paths; this review does not label those historical runs as new.
Later intentional fixture payload changes belong to their own feature increments,
not the Endpoint migration. The frozen IcyDB engine and Canic sources are unchanged.

## M1 persistent records

```sh
make m0-setup
make m1-records
make db
db schema
db query --limit 3 --min 40
db query Entry --min 40 --limit 3 --select id,amount
```

The explicit ULID issuance witness runs with `make m1-records-wasm`. It passes
operation time and deterministic test randomness to the real `UlidGenerator`,
inserts generated primary keys, and checks same/backward-time ordering, unchanged
invalid-time refusal, consumed IDs after normal application/database refusals,
complete rollback after a late trap, and explicit checkpoint restoration after
upgrade. The fixture's heap state intentionally disappears on upgrade; this does
not qualify automatic durable issuer recovery or cross-canister uniqueness.
No schema default or managed timestamp attribute is implemented by this witness.

The separate literal-default witness in `make m1-records-wasm` uses `DefaultRow`
and the real typed insert builder. It checks omission versus explicit zero/false/
`None`, unique default collisions, missing/oversized inputs, full backing rollback
after refusal or a late trap, replacement/no-op revisions and unchanged upgrade.
Native cases cover every integer width, canonical default identity and refusing a
changed policy without touching storage. The schema fixture has 30 entities and
eight named types; its expected hash includes independently framed default and
managed-policy bytes. `db schema` displays those policies in **Info**.

The managed-time witness uses `ManagedRow` and the test-support batch clock with deterministic
fixture times. It checks one batch time across rows, preserved creation,
changed update indexes, byte-identical no-ops at earlier/equal/later times,
ownership/regression/uniqueness refusals, late-trap rollback and unchanged upgrade.
Native cases also cover independently selected roles, full-batch refusal,
corrupt stored timestamp order, exact policy admission and incompatible reopening.
No new clock, transport policy, persistent counter or historical reader is added.

The Principal-key witness uses `PrincipalKey`: management/short/29-byte identities,
length-first pages, exact lookup, cycles including `Some(empty Principal)`, unique
rank exchanges, restricted deletion, no-ops, late traps and upgrade preservation.
Native scalar-key tests add literal row/index frames, malformed lengths and wrong
owners; previously supported integer/ULID schemas retain their fingerprints.

The Account/Subaccount-key witness covers typed pages and direct lookup, mixed
reference cycles, canonical default-account aliases, duplicate targets, restricted
deletion, unique swaps, no-ops, rollback and upgrade preservation. Native scalar-key
tests independently frame owner/subaccount bytes and reject truncated, oversized,
trailing and wrong index owners. No transport bytes are used as durable keys.

The first scalar slice uses the real `ic-db` library and `#[entity]` generator.
Its [shared declarations](ic-db-m1-records-schema/src/model.rs) are a private qualification
crate whose [own build script](ic-db-m1-records-schema/build.rs) generates the compiled
schema imported by the Wasm canister. Host-only `ctor`
registration collects full Rust paths; the second stage validates and seals the
selected module's schema, then emits its typed assembly and expected fingerprint.
Document's imported Entry type and OptionalLink's Self target exercise compiler
resolution. Logical names now define stored identity: optional entity/index
`name` overrides replace numeric IDs, and references infer a sole reverse index
or select one by name. Contract grammar 2 refuses old numbered manifests intact.
Native tests include known physical-handle collisions and unchanged backing on
admission refusal; full names remain authoritative. `make m1-records` additionally
selects real constructor collection and deterministic/duplicate/late/missing-target
host checks. The existing golden fingerprint and Wasm checks qualify the resulting
runtime; ctor is absent from the Wasm dependency graph even with `ic-db/build` enabled.
Native checks cover canonical codecs/schema identity, cross-entity batches,
final-state uniqueness (including swaps), unchanged refusals, indexes and reopen.
Literal keys and payload bytes supply independent representation checks.
`SignedKey` and `WideKey` qualify Int128/U256 primary keys and mutual references
in Wasm: signed minima, the U256 high half, paging through MAX, index owners,
uniqueness exchanges, no-ops, rollback and unchanged upgrade. Native cases cover
every integer width with independent physical-key vectors and malformed owners;
reference type mismatches refuse during schema admission.
`KeyRow` and `Numbered` qualify supplied ULID/Nat64 primary keys, typed paging,
full-width index owners, final-state mixed-key reference cycles and restricted
deletion. Native corruption checks use literal physical row/index keys; Wasm
checks include no-ops, refusals, unique exchanges, rollback and unchanged upgrade.
`DecimalRow` qualifies declared scale 2, exact 17-byte rows, numeric key ordering,
equivalent-value uniqueness/no-ops, coefficient limits, malformed stored scales,
rollback and upgrade. Native checks additionally compare cross-scale ordering
against independent I256 arithmetic and exercise scalar collection corruption.
`TimeRow` qualifies signed Unix-millisecond timestamps and unsigned durations,
with optional unique ownership and ordered secondary indexes. Retained IcyDB
regressions cover pre-epoch flooring, RFC3339 offsets/fractions, text overflow
and arithmetic across the full unsigned duration domain. Independent native/Wasm
bytes cover minima/maxima, absence, collection keys, corrupt framing, no-ops,
unique exchanges, rollback and unchanged upgrades. Both time types share the
ordinary codec and commit path; no clock or managed timestamp is involved.
`DateRow` qualifies bounded Gregorian dates as signed epoch days, including
pre-epoch order, optional uniqueness exchanges and invalid-domain refusal.
An independent native month-by-month counter checks every day in years 0000–9999
against the adapted calendar algorithm. Native/Wasm witnesses also cover exact
bytes, malformed rows/indexes, collections, rollback and unchanged upgrade.
`UlidRow` qualifies exact 16-byte ULID values across the 80-bit suffix boundary,
the top bit and the full maximum. Native checks cover independent row/schema
bytes, canonical uppercase text, collection keys and the 4 KiB row limit. Wasm
checks cover parsing, byte order, optional uniqueness exchanges, no-ops/refusals,
late traps and unchanged upgrades. The built fixture imports only `ic0`.
The feature-disabled `ulid` dependency still declares `web-time` on Wasm, but its
browser code is not reachable here. No ULID generation or entropy path is enabled.
`AccountRow` qualifies Account/Subaccount storage and secondary indexes. Native
checks cover all owner lengths 0–29, independent bytes/order, default-subaccount
identity in sets/maps, duplicate stored keys and the row byte limit. Wasm checks
cover optional uniqueness, zero no-ops, final-state exchanges, malformed input,
late traps and unchanged upgrade, including complete backing comparisons.

**Default Account storage (2026-12-02).** Compared the records Wasm at
`36b22f6` and the compact Account codec with the same dependency lock and release
settings. Each fresh PocketIC canister received 32 inserts per update for 32
updates. Each row stored its unique 29-byte owner in two Account fields and two
secondary keys. The standalone Subaccount field was identical in both builds.

| Default rows / 1,024 | Stable growth, before → after (KiB) | First update (cycles) | Following 31 updates combined (cycles) | Total cycle change |
| ---: | ---: | ---: | ---: | ---: |
| 0 | 1,088 → 1,088 | 39,118,969 → 39,213,621 | 1,590,169,561 → 1,592,765,205 | +0.17% |
| 924 | 1,088 → 896 | 34,840,916 → 33,967,576 | 1,469,660,996 → 1,385,693,561 | −5.64% |
| 1,024 | 1,088 → 896 | 34,840,916 → 33,967,576 | 1,456,280,440 → 1,367,708,023 | −6.00% |

Each default Account saves 31 encoded bytes per occurrence. Every nondefault
Account adds one. The measured stable growth includes allocator pages and index
storage. The full uncompressed fixture Wasm grew from 960,635 to 960,786 bytes
(code section 901,724 to 901,951). The installed benchmark measures write calls.
To repeat after `make m1-records-artifact`, run:

```sh
IC_DB_M1_RECORDS_WASM="$PWD/qualification/target/evidence/m1/records.wasm" \
  bash scripts/with-pocketic.sh cargo test --manifest-path qualification/Cargo.toml \
  --locked -p ic-db-m0-rollback-driver --test account_keys account_storage_cost -- --ignored --nocapture
```

**Standalone Subaccount follow-up (2026-12-02).** The baseline already used
compact Account fields. All 1,024 rows had default Accounts and each row stored
the standalone Subaccount twice, once in the row and once in an index. The
same installed benchmark varied the standalone value independently.

| Zero standalone rows / 1,024 | Stable growth, before → after (KiB) | First update (cycles) | Following 31 updates combined (cycles) | Total cycle change |
| ---: | ---: | ---: | ---: | ---: |
| 1,024 | 896 → 896 | 33,967,576 → 33,185,704 | 1,367,708,023 → 1,324,983,196 | -3.10% |
| 924 | 896 → 896 | 33,967,576 → 33,185,704 | 1,369,998,400 → 1,329,288,118 | -2.96% |
| 0 | 896 → 896 | 33,967,576 → 33,987,385 | 1,367,708,023 → 1,369,007,876 | +0.09% |

With all zeros, the two occurrences saved 62 bytes per row, or 62 KiB of
encoded data overall. All three distributions still grew by 14 stable-memory
pages. The uncompressed records fixture grew from 960,786 to 961,995 bytes.

`FloatRow` qualifies finite Float32/Float64 extremes, normals/subnormals, zero
normalization and optional unique exchanges. Native tests compare key order to
primitive numeric comparisons, including deterministic raw-bit samples, and
check collection-key equality and malformed unindexed data. Wasm tests check
exact bytes, refusal before mutation, no-op zero rewrites, late traps and upgrade.

The `BigNumbers` fixture adds full-domain U256 values, optional unique ownership
and compound index ordering. Its independent byte vectors cross the 128-bit
boundary and highest bit; native collection tests also exercise U256 keys and
row-byte limits. Wasm checks cover final-state swaps, refused/no-op writes, late
traps and unchanged upgrade, comparing complete backing as well as rows.
Typed reads decode once; generated key extraction reuses the decoded value.
Batch construction extracts keys from the value it has just validated/encoded.
Stored-key inspection in mutation and reference preparation now uses one shared
schema-driven reader. It borrows text/blob payloads and retains only bounded key
scalars, replacing generated whole-entity decoder callbacks. A native corruption
witness puts a 1,024-byte blob before keys and text after them: bad lengths,
presence/boolean tags, UTF-8, trailing bytes and physical-key disagreement refuse
replacement, deletion and reference insertion without mutation. A malformed
non-key field on a surviving dependent also refuses reverse-reference inspection.
This does not qualify selective fluent query execution or measure cycle savings;
the supplier still materializes the row buffer and all fields remain validated.
Corruption controls inject malformed rows, mismatched physical primary keys and
stale index owners, ensuring this reduction preserves the read trust boundary.
Stored fields now include signed/unsigned 8/16/32/64/128-bit integers, Bool, Principal, bounded UTF-8 Text, Blob and
their optional forms.
Signed tests cover the complete i64 endpoints, negative/zero values, absence,
literal fixed-width little-endian vectors, truncated/extra payloads, no-op revision
preservation and incompatible signed/unsigned schema refusal. Native and Wasm
reopen checks preserve the exact values. Signed secondary indexes are qualified
below; the later primary-key witness qualifies signed primary keys.
The separate WideNumbers fixture checks required/optional 128-bit integers,
including signed extrema, unsigned maximum and values just beyond 64 bits.
Independent 16-byte scalar vectors and schema hashes qualify encoding;
truncation, surplus bytes and incompatible width/signedness refuse. Native and Wasm
checks preserve all bits across writes, no-ops, traps and reopen. Wide secondary
indexes and later primary keys are qualified below. This codec probe does not
qualify arithmetic; the later scalar-sum coverage above owns that evidence.
NarrowNumbers exercises required and optional 8/16/32-bit integers using IcyDB's
exact-width/extrema regression cases. Independent literal payloads and a schema
fingerprint cover 1/2/4-byte encoding, signedness, all truncated prefixes, surplus
bytes and invalid presence tags. Native reopen rejects changed widths/signedness
without mutation; Wasm checks extrema, absence/zero, no-op revisions and late-trap
rollback. Native field types enforce representability before database entry;
there is no cast from a generic widened value that could silently truncate.
IdentityRow carries over IcyDB's principal identity cases: management (zero bytes),
anonymous, short opaque identities and the 29-byte maximum. Native tests use an
independent contract fingerprint and literal framed bytes. Absent and present-empty
optional principals differ; 30-byte values, excessive lengths, invalid presence,
truncation and trailing bytes refuse. Corrupt accessed principal fields also refuse
replacement/deletion during shared key inspection without changing backing.
Wasm checks required/optional identity bytes, raw decoder refusals, no-op revisions,
late-message rollback and unchanged upgrade. Wire transports opaque test bytes;
the product uses Platform Types for identity and its own codec for persistence.
Principal secondary indexes are now qualified alongside signed/unsigned integer
indexes. Native checks cover all widths, exact operand types, Principal ordering
at every length, compound boundaries, unique exchanges, corrupt entries and
restricted deletion through mixed-type reverse indexes. Wasm checks exercise
Principal uniqueness and signed score ordering, including duplicate secondary
values, final-state swaps, refusals without writes, late traps and unchanged
upgrades. Required Bool/Text indexes are also qualified: complete leading-field
matching, empty/NUL/Unicode order, tuple boundaries, uniqueness, byte bounds,
replacement and deletion. Native checks enforce the 512-byte complete-key cap,
including escaping and primary-key suffixes, while retaining 4 KiB row bounds.
Wasm checks Document's `(published, title)` index through
updates, bounds refusals, late traps and unchanged upgrades. Original admitted
key bytes remain unchanged; semantics version 2 changes fingerprints and refuses
prior wider-key contracts intact. A supplier-level read witness injects a 513-byte
raw key and proves refusal before its payload is read, without changing backing.

Blob qualification carries over IcyDB's empty, zero-bound and over-limit cases.
Literal length-framed payloads contain non-UTF-8 bytes; absence differs from an
empty blob. A 1,024-byte bulk value is encoded directly within field/row bounds.
The private raw-decoder query checks literal payloads, invalid presence tags,
truncation, trailing bytes, u32::MAX lengths and oversized rows on 32-bit Wasm;
Wire carries these bytes opaquely and does not encode/decode the stored record.
Malformed, oversized and incompatible stored values refuse. The BinaryObject
Wasm fixture verifies limit refusals before mutation, no-op revisions, message
rollback and unchanged upgrade; whole-row limits remain independent of fields.
Checks distinguish absence from empty/zero/false, count text bytes rather than
characters, reject oversized writes and stored payloads, retain the whole-row byte
envelope, and preserve values and per-entity revisions across reopen. Independent
SHA-256 vectors cover the original Nat64 contract, mixed types and references.
Required and optional Nat64 references use a declared ordinary index beginning with the
reference field. Native checks cover missing targets, final-state insertion,
repointing/deletion, cycles, self references and a 31-dependent removal batch.
Wasm checks verify the same core refusal/composition boundary and reopen. No
recursive cascade or nested reference support is implied. OptionalLink exercises
absence without a target, present zero/max targets, self-reference, final-state
unlinking/deletion, unchanged refused writes, no-op revisions, late-trap rollback
and unchanged upgrade. Native cases additionally cover independent references,
31-dependant unlinking, literal absent/present reverse keys, incompatible optionality
and malformed rows/index owners. The console includes its empty schema for inspection.
Named types add EnumRow and NestedRow fixtures. The latter combines bounded Text,
Nat16, optional records, unit/payload variants and boxed recursion. The host/target
schema pipeline discovers each reachable definition once. Independent byte/hash
oracles qualify canonical order and the named-type suffix. Native checks cover
transitive type changes, reordered fields, required cycles without a finite base,
corrupt unindexed payloads on delete/replace, exact depth and 256-node boundaries
(including sibling fields), and the complete 4 KiB row envelope. Wasm checks cover
malformed payloads, oversized values, depth/node refusals, no-op revisions, late
traps and upgrade/reopen. Earlier unit-only manifests refuse without mutation.
Inspection shows bounded named-definition tables without recursively expanding
links. ListRow adds optional text lists, ordered Nat16 lists and recursive
ListNode children. Independent count framing and schema hashes cover list bounds.
Native checks distinguish absence/empty, preserve order/duplicates, reject bad
UTF-8/counts/truncation, and enforce sibling item totals, empty-record node counts,
depth and the full 4 KiB row envelope. Wasm checks include malformed input,
preparation refusals, no-op writes, late traps and exact upgrade preservation.
Counts are admitted before allocation or traversal; all lists in a row share a
256-item budget alongside the 32-depth/256-structured-value bounds. SetRow adds a
named Int16 Scores set. Native cases exercise every admitted scalar family and
borrowed stored inspection, numeric order versus row-byte order, construction
order independence, absence/empty, mixed list/set totals, whole-row bytes,
duplicates/descending entries, incompatible reopen and unchanged failed writes.
The Wasm set case verifies literal bytes, malformed input, no-op revision/backing,
preparation refusal, a late trap and unchanged upgrade. Inspection names the set
and its element/count bounds. Collection indexes, nested references/indexes,
non-scalar set elements remain unimplemented.
MapRow adds an Int16-keyed Rates map with optional bounded text values. Native
checks distinguish missing/absent/empty values, prove canonical key order and
refuse duplicate keys with different payloads before overwrite. Recursive maps,
lists inside map values, zero counts and the 4 KiB row boundary exercise shared
budgets. Corrupt unindexed map contents refuse reads, replacement and deletion
without changing backing. Wasm checks exact bytes, malformed entries, no-op
revisions, preparation refusals, late traps and unchanged upgrade. MapTree's
independent bytes exercise the exact 32-depth/256-node limits in Wasm. Inspection
shows key/value roles, optionality and map bounds. Non-scalar keys, map member
indexes and nested references remain unimplemented.
The Wasm host checks generated inspection, sparse page progress, indexes,
normal errors versus late application traps, atomic revisions and unchanged
upgrade/reopen. Full raw stable-memory comparisons include supplier metadata.
`make m1-commit-failures` separately builds the host's `fault-injection` feature.
It delegates backing identity and IO to the real supplier, traps after each
observed backing write in a three-row replacement including a dependent repoint,
and rejects a real `grow()`
request with `-1` during a 32-row insert batch. Raw backing/extent,
indexes and revisions must revert; the identical operation must succeed on retry.
It also exhausts the actual IC instruction meter after the first backing write
inside that replacement. A fixed 4 KiB scratch buffer is repeatedly filled until
PocketIC reports `CanisterInstructionLimitExceeded`; no synthetic budget counter
or explicit application trap substitutes for that failure. Full raw backing,
revision, reference and index checks remain unchanged after rejection. The later
successful replacement proves the instruction fault does not leave the host armed
or poison retry. This carries over IcyDB's instruction-refusal preservation
invariant using IC DB's message rollback boundary, without its budget machinery.
The current 30-entity fixture with codec v3, retained host setup and Storage 0.74.1
covers 137 replacement writes and reaches growth with the insert batch starting
at ID 1700. That batch performs 1,326 backing writes, one growth request and
expands from 26 to 34 physical pages. These are
version-specific observations, not layout assertions or performance measurements.
The test discovers boundaries instead of depending on those counts. Reopen after
unchanged upgrade also passes. Instruction exhaustion is qualified at this selected
post-write boundary; completion within the instruction envelope for all accepted
shapes, additional corruption cases and other workloads remain M1 work.

Private Wire exports are test controls, not a production adapter. `make db`
installs six Entry rows and one record each for Document, WideNumbers, BinaryObject, NarrowNumbers and IdentityRow;
every CLI session is fresh. Clap
owns argv and console command admission; empty console lines remain silent.
Fault controls are compiled only for the dedicated probe and excluded from the
ordinary CLI host. The product library has no injection feature or durable fault
state; the instrumented host must not be used for comparative performance claims.
The M0 maintenance fixture remains available only through its dedicated probe.
Remaining scope includes other identity/composite primary keys, nested references
and broad fluent queries. Supplied integer/ULID/Principal/Account/Subaccount primary keys and exact reference
types use the shared paths qualified above. Secondary-index capabilities follow
the current product type contract.
Ordinary indexes retain absent values; optional unique indexes require explicit
`present_only` membership for every optional component. Native checks cover
compound guards, reverse-reference admission, omitted-entry row validation and
corrupt presence; Wasm checks absent/present order, unique swaps, transfer,
late-message rollback and unchanged upgrade. `db schema` projects membership
alongside the compiled entity descriptions, including the
Document-to-Entry reference, its `(entry_id, score)` reverse index and IdentityRow's
unique owner and present-only optional identity indexes, plus Document's
`(published, title)` and optional priority indexes;
the current `query` command reads Entry only. The private Wasm controls test
Document updates and unchanged-upgrade persistence.

The current M1 selection uses Storage 0.74.1, Runtime/macros/guard 0.22.5 and
Types 0.20.4, Wire 0.22.2 and Testkit 0.106.0/PocketIC 16.1.0. Testkit's
transitive Platform resolves to 0.33.5.
Prior recorded M0/baseline results used the versions stated with that evidence;
the updated lockfile does not retroactively requalify those results.

## Batch upsert in the records fixture

The 0.37.0 records fixture read each primary key before choosing insert or replace.
Matched PocketIC runs used fresh installations, identical U256 inputs and the same release
build settings. Whole-call cycles came from the ordinary endpoint. A second pair of
builds bracketed its handler with the IC instruction counter. The 16-row journey
inserted unique keys, replayed the identical batch, replaced all 16 values, then
submitted the 16 replacements with the first key appended a second time.

| Operation | Instructions before | With batch upsert | Charged cycles before | With batch upsert |
| --- | ---: | ---: | ---: | ---: |
| Insert | 8,015,757 | 7,472,443 | 17,421,604 | 16,878,290 |
| Identical replay | 2,141,079 | 1,381,299 | 11,545,935 | 10,786,198 |
| Replace | 9,217,350 | 8,466,779 | 18,622,249 | 17,871,678 |
| Refuse duplicate target | 2,155,490 | 1,395,743 | 11,710,983 | 10,951,236 |

The replay and duplicate refusal preserved the entire stable backing. The saving
comes from removing the fixture's preliminary lookup. As a read-path control,
a two-row fluent page over eight seeded rows took 158,602 execution instructions
with eight reachable entities and 153,218 with 32, identical before and after.
The 16 retained DISTINCT and repeated-key probes ranged from equal cost to 250
additional charged cycles per call. Uncompressed Wasm shrank by 11,309 bytes
for records, 10,507 for jobs and 12,237 for the retained console. The two fluent
entity-growth builds each grew by six bytes.

## Maximum write envelope

```sh
make m1-write-envelope
```

`EnvelopeRow` exercises 32 rows of exactly 4096 encoded bytes, with eight
four-field indexes each. Its zero-heavy text components form complete 512-byte
keys; an unindexed 3821-byte Blob fills each row to the maximum. The 128 KiB row
batch creates 256 entries containing 128 KiB of index-key bytes. Replacement
changes the leading text value and produces 511-byte keys. A separate four-field
513-byte key case refuses before mutation even though its row fits easily.
The driver independently assembles all row/index bytes, then reads both complete
namespaces through bounded private audit calls. The audit reads up to eight rows or 64 index entries per reply;
continuation uses the last returned key without duplicate metadata.

The Wasm journey covers oversized row/batch/key refusals, insertion, all eight
indexed reads, byte-identical no-ops, duplicate refusal, late-trap rollback,
replacement with changed keys, unchanged upgrade and complete deletion. It records
IC instructions over reopen/construction/preparation/commit and whole-update cycles.
This is a selected shape on a small database, not proof of every type/constraint
combination, tree size, allocation history or peak heap envelope. IC Storage owns
allocation behavior; repeat the evidence after its planned overhaul.

The 512-mutation count boundary is qualified separately with 512 rows of 252 bytes
and eight four-field indexes per row. Each inserted index key is 473 bytes.
The installed probe checks all 512 rows and 4,096 index entries against an
independent byte oracle, rejects 513 rows with stable backing intact, rolls back
a trapped replacement, retries it, upgrades, deletes all 512 rows and checks
that both physical namespaces are empty. The 33-row full-size case independently
exercises the 128 KiB payload limit.

| Atomic operation on 512 rows | IC instructions | Whole-update cycles | Allocated Wasm linear memory after call |
| --- | ---: | ---: | ---: |
| Insert | 3,674,856,834 | 3,681,868,909 | 5,701,632 bytes |
| Replace all eight index keys per row | 8,471,698,369 | 8,478,710,085 | 9,699,328 bytes |
| Delete after upgrade | 3,527,262,665 | 3,534,275,232 | 5,505,024 bytes |

The fresh canister started with 1,179,648 bytes of linear memory. The status
readings include the allocator's retained pages. Peak live allocations and
other store populations or index shapes can differ.

The earlier semantics-v2 key-cap run, before host reuse and operation-specific
revision admission, recorded:

| Operation | Instructions | Whole-update cycles |
| --- | ---: | ---: |
| Insert 32 maximum rows | 89,485,042 | 96,494,127 |
| Replace all 32 and their index keys | 175,000,090 | 182,009,175 |
| No-op replacement | 23,204,470 | 30,213,555 |
| Delete all 32 | 92,956,462 | 99,967,599 |
| Refuse a 33-row batch | 8,817,197 | 15,826,455 |
| Refuse a 4097-byte row | 1,862,320 | 8,871,463 |

Indexed reads use 19,553,560–19,769,806 instructions. Physical stable allocation
is 2,228,224 bytes after insertion and deletion; logical cleanup does not shrink it.
Refusals, no-ops, traps and upgrade compare complete backing, including supplier
metadata. Artifact SHA-256:
`fb57769bb7a0b813c432989a29cd16873a344850a7a8030ca08781f05544a9b8`.
Those logs and independent identity evidence remain under `target/evidence/key-bounds/`.

The earlier wider-key run is historical evidence under
`target/evidence/write-envelope/`; it used 8169-byte keys, approximately 950M
insert and 1.96B replacement instructions, and 3,801,088 physical bytes. The new
fixture moves most payload out of the indexes while retaining full-size rows.
Those costs are different workloads, not a like-for-like optimization claim.
The former large-key transport-failure regression was removed when that reply
shape ceased to be part of the supported key contract.

## Matched high-fan-out writes

The retired `make m1-envelope-comparison` selected the baseline's `envelope`
fixture feature. Ordinary scalar builds do not include that schema or its controls.
It runs 32-row inserts and replacements with the same eight four-field indexes
on both engines, using four 48-byte zero-filled Text values and empty unindexed
padding per row. Every row is checked against independent logical values after
each write; queries check
current and obsolete leading-field membership. IcyDB's explicit journal settling
is reported separately and included in total instructions. This is the same
logical workload, not identical codecs, storage layout or generated host schema:
IC DB uses its 30-entity qualification host with other fixture rows already present;
IcyDB uses Entry plus EnvelopeRow, initially empty.
It is not a Wasm-size or planner comparison.

The original 1018-byte values cannot be a matched successful-write benchmark:
frozen IcyDB caps the **whole index key at 512 bytes** (individual components at
487). The earlier IC DB stress fixture created 8169-byte keys. IC DB now adopts
the same complete-key cap. The comparison verifies IcyDB's refusal with unchanged
stable bytes before running the smaller
common workload. The comparison remains historical evidence. Use `make m1-write-envelope` for current IC DB write qualification.

Source/lock hashes, compiler, features, Wasm artifacts and raw measurements are
recorded under `target/evidence/envelope-comparison/`. The initial oversized-key
attempt is retained there separately. The frozen IcyDB source is unchanged.

The earlier 0.7 comparison, before host reuse and operation-specific revision
admission, passed under the recorded locked suppliers and release profile.
Instructions, excluding transport framing, were:

| Operation | IC DB operation/total | IcyDB operation | IcyDB settling | IcyDB total | IC DB reduction vs total |
| --- | ---: | ---: | ---: | ---: | ---: |
| Insert all 32 | 76,139,333 | 184,260,093 | 277,663,037 | 461,923,130 | 83.5% |
| Replace all 32 and their index keys | 149,570,696 | 528,829,971 | 661,556,087 | 1,190,386,058 | 87.4% |

IC DB has no settling messages. Against just IcyDB's immediate operation, the
reductions are 58.7% and 71.7%. IcyDB needs one settling call after each measured
write under this harness policy; that policy is not a throughput benchmark or a
claim about Canic scheduling. Whole-update cycles are 83,167,906 / 156,599,238
for IC DB and 476,111,521 / 1,204,574,566 including settling for IcyDB.
Initial startup and the oversized-key refusal are reported separately, outside
the successful-write totals. Both engines' final row values and relevant index
membership checks pass. No SQL is enabled on either side. These are workload
observations, not an attribution of every saved instruction to the missing WAL.

Artifact SHA-256:

- IC DB: `fb57769bb7a0b813c432989a29cd16873a344850a7a8030ca08781f05544a9b8`.
- IcyDB: `8addf7680016ce09bb0fc3c0c2667010045a6071b4752aa1937e3f288b2de9c6`.

## Single-store width on PocketIC

`make m1-store-width` builds the temporary game schema with the schema owner's normal
build script, installs its consumer Wasm, and runs two updates separated by an upgrade
to the same executable. The first inserts a spell and its referenced ability in one
batch, dependent first. The second reopens the same allocation, reads the last
entity, verifies that deleting its referenced ability refuses intact, then deletes
both together. All intervening entities have just a primary key and no rows.

The current workload also seeds 512 additional abilities before upgrade and
deletes all 512 in one atomic batch afterward. It verifies every deletion outside
the instruction counter. At DB 0.48.0 the measured commit used 116,557,703
instructions at width 32 and 125,279,376 at width 128 (+7.48%). Both stores
had one incoming relation and identical row data. This measures the complete
commit, including ordinary row and index work. Per-update cycle totals also
include setup or verification and cannot be attributed to the delete alone.

Measured 2026-11-20 with PocketIC 16.1.0. The 32-entity case used the original
32-entity admission limit. The same build refused 33 during schema generation with `InvalidSchema`.
For the other three measurements, a disposable source copy changed only the
schema admission comparison from `entities.len() > 32` to `entities.len() > 500`.
The initial supported increase was to 128. The 500-entity column records the earlier experiment. Exercise a selected width with
`make m1-store-width STORE_WIDTH=72` (also accepts 32, 33, 128 and 256). This probe is
independent of the historical entity-growth benchmark.

| IC instructions per operation | 32 | 33 | 72 | 500 |
|---|---:|---:|---:|---:|
| Cold compiled schema admission | 254,023 | 264,846 | 539,104 | 3,688,806 |
| Database creation | 4,854,927 | 4,967,513 | 11,705,426 | 109,347,032 |
| Two-row insert commit | 1,322,112 | 1,321,215 | 1,476,681 | 1,866,360 |
| Post-upgrade database open | 158,540 | 158,540 | 178,150 | 195,150 |
| Late-entity primary lookup | 71,805 | 71,827 | 87,463 | 218,154 |
| Restricted delete refusal | 306,590 | 306,635 | 368,321 | 551,766 |
| Two-row delete commit | 1,386,767 | 1,386,879 | 1,588,653 | 2,170,807 |

Whole-update cycles (create and insert / reopen and delete) were
14,048,058 / 9,676,069 at 32, 14,171,274 / 9,687,093 at 33,
21,339,080 / 10,299,478 at 72 and 122,520,346 / 14,494,760 at 500.
Admission was cold on both calls. Creation and open exclude schema admission,
host bootstrap and lease acquisition. Commit timings exclude caller-side batch
construction. Each cell is a single measured execution on a sparsely populated
schema. The lookup includes typed admission and storage access. An unchanged-code
upgrade exercises reopen. The experimental 500-entity build reproduced the recorded
instruction and cycle counts. A separate native copy migrated 499 entities to
a 500-entity target, reopening persisted progress at positions 31, 32, 255,
256 and 498 before validating and publishing. A producer declaring 501 distinct
entities refused during schema generation in that experiment.

When the supported cap was 128, `make m1-store-width STORE_WIDTH=128` passed
on PocketIC. The create-and-insert update used 33,894,476 cycles and the
post-upgrade update used 11,165,683 cycles. A separate native migration with
128 source and target entities resumed at positions 31, 32, 126 and 127, then
validated and published. A producer with 129 distinct entities failed schema admission.

### 256-entity store qualification

The same producer-owned game schema ran at widths 128 and 256 on the same checkout. The fixture verified its rows and strong-reference enforcement after an executable upgrade. Counts below are IC instructions for the indicated operation on this workload.

| Operation | 128 entities | 256 entities |
| --- | ---: | ---: |
| Cold schema admission | 1,127,601 | 2,249,203 |
| Store creation | 12,722,222 | 27,495,839 |
| Two-row insert commit | 752,306 | 807,738 |
| Post-upgrade store open | 267,347 | 269,858 |
| Late-entity primary lookup | 68,094 | 72,505 |
| Restricted delete refusal | 304,872 | 332,110 |
| Two-row delete commit | 1,120,482 | 1,185,258 |
| 512-row delete commit | 126,313,979 | 142,202,712 |

The separate indexed-growth fixture makes all entities and eight fluent shapes per entity reachable. The uncompressed Wasm sizes were 941,787 bytes at 128 entities and 1,502,620 at 256, or 4,382 bytes per additional entity. Both fixtures use the same groups of 16 entities for request dispatch. The native maintenance regression reopens a checkpoint written at position 255, copies the final row, validates and publishes. Schema admission refuses 257 distinct entities.

## Controlled entity growth

```sh
make m1-entity-growth
```

One private qualification host builds with 1, 8 or 32 distinct entities, each
with three Nat64 fields and the same `(category, id)` index. A single update
endpoint selects the entity and operation from runtime input. Every entity's
typed insert/replace/delete, lookup, primary page, index-prefix read and tuple
mapping stays reachable. The driver independently checks the same primary key
with different values in all entities, old-index removal, atomic revisions,
unchanged upgrade and complete deletion. Each shape has a fresh-host build and
a `retained-host` build. The latter retains the supplier runtime and immutable
Schema only; each call clones the schema and opens a new database/lease, checking
its current manifest. Explicit revision reads and batch preparation validate the
needed counters. The product exposes ordinary
Schema cloning, not a cache registry or a second admission path.
This isolates equivalent-entity growth;
it does not vary endpoint counts, field shapes or query syntax.

Host Artifacts inspects uncompressed Wasm/code-section bytes and verifies the
fixed export set. Four IC counter intervals record host bootstrap, acquiring the
allocation lease, schema construction/clone and database open. A fifth records
the selected operation plus its lookup/page/index/revision observations. All
five belong in the complete call; the fifth is not a standalone mutation cost. Update-cycle deltas include
transport and system charges. Read-only observations also use the one update
endpoint, so those cycle values are not query-cycle estimates. Every sample is
retained under `target/evidence/entity-growth/`, alongside artifacts, source/lock
hashes, feature trees and compiler/build settings. The release profile matches
the scalar comparison; there is no post-link optimization. Installation cycles
include initial setup. After unchanged upgrade, the first call rebuilds cold
state, commits a replacement and traps; complete stable bytes must roll back.
The next call must return the old row/index/revision, then deletion proves the
lease/runtime remain usable. Cold and warm instruction samples stay separate.

This follows IcyDB's
[controlled composition investigation](https://github.com/dragginzgame/icydb/blob/6d421e3601a3d71e42af23ea5fe6b168cb6ef2ac/docs/design/0.260-runtime-footprint/w1-reconciliation.md):
distinguish the first reachable engine path from the incremental cost of more
entities, and do not infer heterogeneous-application growth from matching simple
records. Its older toolchain/Canic workload is a methodological reference, not
a subtraction baseline. No IcyDB or Canic source is modified or copied.

Current 0.7 results (Rust 1.100.0, Storage 0.74.1, Runtime 0.22.5,
Testkit 0.106.0/PocketIC 16.1.0; native driver Platform 0.33.6):

| Host | Entities | Wasm bytes | Code-section bytes | Opening instructions | Complete measured instructions |
| --- | ---: | ---: | ---: | ---: | ---: |
| Fresh | 1 | 220,953 | 200,243 | 433,718 | 516,225 |
| Retained, warm | 1 | 222,375 | 201,491 | 98,590 | 181,208 |
| Fresh | 8 | 261,066 | 239,900 | 555,709 | 671,197–687,321 |
| Retained, warm | 8 | 262,495 | 241,155 | 106,972 | 222,606–238,781 |
| Fresh | 32 | 398,506 | 376,151 | 959,989 | 1,090,306–1,134,854 |
| Retained, warm | 32 | 399,925 | 377,396 | 112,606–112,661 | 243,256–287,842 |

Instruction ranges are the per-entity read observations after every row has been
replaced. Each includes a lookup, primary page, index read, revision read and tuple
mapping. There is one row per entity; the total dataset grows with entity count.
At 32 entities, whole-update cycles fall from 8,104,083–8,148,631 to
7,252,307–7,296,893: about 10%, versus roughly 75–78% fewer measured instructions.
These are not standalone lookup or query costs. Query-message heap retention is
not qualified by this update-only fixture; do not apply its warm costs to
query-only traffic. The first successful call following the upgrade/trap sequence
costs 1,125,788 measured instructions in the retained 32-entity build;
later calls reuse the freshly prepared host state. Initialization is not free.
The preceding trapped execution is checked for rollback but its cost is not
included in that successful-call figure or the warm table.

From 1 to 32 fresh entities, growth is 177,553 total bytes and 175,908 code bytes:
approximately 5.7 KB per additional equivalent entity. This includes generated
codecs/metadata, typed generic paths, mapping closures and fixture dispatch.
It does not identify those contributions individually or prove all generic
execution is shared. Identical layouts also permit compiler merging; richer
schema/query/endpoint growth remains unmeasured.

The fresh 32-entity opening breakdown is:

| Stage | Instructions |
| --- | ---: |
| Storage runtime construction/bootstrap | 304,904 |
| Acquire allocation lease | 5,340 |
| Validate/hash executable schema | 543,034 |
| Load collection and validate manifest | 106,711 |

This carries forward IcyDB's
[separation of cached runtime facts and current durable authority](https://github.com/dragginzgame/icydb/blob/6d421e3601a3d71e42af23ea5fe6b168cb6ef2ac/crates/icydb-core/src/db/session/accepted_schema/mod.rs).
Its accepted-root publication/invalidation tests establish the stale-authority
failure to preserve; IC DB does not copy the registry cache, historical schema
reconciliation or runtime-DDL invalidation. Only immutable executable metadata
and supplier host custody survive calls here; no database handle, lease,
manifest, incarnation or revision is cached. The native `schema_reuse` test
checks independent allocations and changed manifest identity under a reused nested
schema. Missing/malformed revisions refuse explicit revision reads and affected
writes, including no-op replacement; exhausted valid counters permit no-ops but
refuse real changes. A mixed batch with a bad counter leaves every row/index and
revision untouched. Other entities' valid writes and ordinary row reads proceed.

The accepted contract now defers revision validation from opening to operations
using that counter. One bounded preparation map holds each touched entity's current
revision and real-change flag, replacing the previous changed-entity set; nothing
survives the batch. This deliberately changes when corrupt metadata is discovered,
not its encoding or repair policy. Row reads need no revision value. Compared with
the preceding all-revision opening run, warm 32-entity opening drops from about
755k to 113k instructions. Relative to the original fresh host's 1.61m, the two
changes remove about 93% of opening work. Residual variation includes storage-tree
size and allocation layout; no constant-cost claim or supplier tuning is made.

Generated schema assembly now reuses immutable metadata per thread, and the local
M1 host retains its supplier runtime. The normal record witness checks cold
queries after upgrade followed by an update and fresh query. The separate growth
fixture still measures update-call costs; query performance and Canic integration
remain unmeasured. The scalar comparison deliberately retains its fresh-host recipe
to isolate the product change: before unit-enum indexes it measured 222,187 total/201,524 code bytes,
with hit/miss/listing 471,698/477,219/771,669 instructions and read/modify/replace
828,387 instructions, 7,842,154 cycles. Its SHA-256 is
`3852bfcdda0d40dea989ce2caa003b35f8c55d5ef34a7727bf1ff09cc32c6186`.
The product change adds a net 2,578 total/2,553 code bytes to that scalar
artifact; every sampled query/write uses fewer instructions. Keeping host setup
adds roughly 1.4 KB at each entity count in the matched growth pair. No schema
attribute, durable representation or product dependency changes.

After unit-enum index support, the same scalar host measures 223,327 total/202,735
code bytes; hit/miss/listing cost 471,717/477,238/772,008 instructions and
read/modify/replace costs 828,471 instructions, 7,842,238 cycles. SHA-256:
`9462837ca78620396b7dffe6c6a34505d4b7e13599b50e98a35b1ee60e9c281b`.
This adds 1,140 total/1,211 code bytes and 19/19/339 query instructions, with 84
additional instructions on the complete replacement journey. The design records
the explicit tradeoff for enum capability. Frozen IcyDB is unchanged. The growth
results below precede enum indexes; they have not been remeasured for this addition.

Enum-keyed collections subsequently add 703 total/701 code bytes: the current
scalar host is 224,030 total/203,436 code bytes, SHA-256
`c8986fdd28897b4390885e596d3909f9efd1e802d87bc26e3bb62fa3d0886318`.
Every sampled scalar read/write instruction count and execution-cycle measurement
is unchanged; frozen IcyDB is also unchanged. This is shared-code overhead only,
not collection-heavy performance evidence.

Artifact SHA-256 values:

- Fresh 1: `7bf7e9e157227e651f0d71675adf5beae2ba90bdfd5afedd6056403ac0c67f57`
- Fresh 8: `1f417f6414152440c74b0adc71d2da147664855684701499ff4aaadcd16c8eb8`
- Fresh 32: `5cc9af5983a68521a6d93517490cc2a4c4ae0774e0a64f9c758a752ef88eafb8`
- Retained 1: `8356b4d6c7f4c5c2f61b1054f7c8124aad5011535982b47a2b56c33d56e588ab`
- Retained 8: `57ab693128bfc06c1070f2249ff497349afc9670f3205879424fbf2fce26c664`
- Retained 32: `2593a4cb9b841396579e15c505db576e2d0ca8c7a61185ca62126938385f70da`

The original 218,020/257,937/394,627-byte fresh-host artifacts and source evidence
remain in `target/evidence/entity-growth-before-opening-profile/`; the subsequent
four-stage breakdown is in `target/evidence/entity-growth-before-host-reuse/`.
The all-revision admission comparison is in
`target/evidence/entity-growth-before-demand-revisions/`, with the preceding
scalar comparison in `target/evidence/records-comparison-before-demand-revisions/`.
The added counter/reply fields and trap branch affect current fixture Wasm;
use the current matched fresh/retained pairs to attribute reuse cost.

## Controlled fluent composition

```sh
make m2-query-growth
```

The existing entity-growth canister and measurement runner build six subjects
with one update endpoint, the same tuple transport, retained host/immutable schema,
scalar codec, index and direct read/write operations. Only selected fluent call
sites, post-fetch application maps and entity declarations vary:

| Subject | Entities | Fluent shapes | Extra mapping branches |
| --- | ---: | ---: | ---: |
| `direct` | 1 | 0 | 0 |
| `direct-entities` | 8 | 0 | 0 |
| `one` | 1 | 1 | 0 |
| `shapes` | 1 | 8 | 0 |
| `maps` | 1 | 8 | 8 |
| `entities` | 8 | 8 per entity | 0 |

The eight distinct `fetch()` call sites exercise comparisons, OR, descending
primary traversal, complete amount sorting, an equality-prefix index, primary
ranges and exclusions. Ingress arguments keep their inputs runtime-selected.
Maps run over fetched entities and change the returned tuple, making their
reachability observable. The mapping delta includes application code and routing;
it is not an isolated measurement of closure monomorphisation.

The driver seeds eight rows per entity with duplicate amounts and independently
checks every selected query/map against ordinary Rust tuples. It verifies the
fixed export set, entity isolation, repeated warm calls, cold opening after a real
upgrade and empty matches. Each call reports separate bootstrap, lease, schema
and open instruction intervals, plus operation instructions. Operation cost
includes result mapping and the fixture's revision/schema observation; external
cycle deltas also include transport and execution overhead. No native or elapsed
time is used as performance evidence.

Artifacts, build feature trees, compiler/profile inputs, dirty-source diff and
input hashes, artifact hashes, raw/code-section byte counts and execution results
are retained under `qualification/target/evidence/query-growth/`. Builds use the
qualification release profile without post-link shrinking. This is a scalar
row-query composition witness, not a full application, aggregate/projection
growth study, Canic endpoint comparison or matched IcyDB benchmark. The frozen
IcyDB composition investigation supplies the method of separating first-use cost
from incremental reachability; no engine code is copied for this experiment.

Initial measurement, before the shared-boundary reduction below, on 2026-11-16
with Rust 1.100.0, `opt-level=z`, fat LTO, one codegen unit,
panic abort and stripped symbols, using the recorded qualification lock:

| Subject | Total Wasm bytes | Code-section bytes | Compared with | Total delta | Code delta |
| --- | ---: | ---: | --- | ---: | ---: |
| `direct` | 231,075 | 209,645 | — | — | — |
| `direct-entities` | 267,211 | 245,320 | `direct` | +36,136 | +35,675 |
| `one` | 268,683 | 245,111 | `direct` | +37,608 | +35,466 |
| `shapes` | 269,880 | 246,279 | `one` | +1,197 | +1,168 |
| `maps` | 271,673 | 248,072 | `shapes` | +1,793 | +1,793 |
| `entities` | 324,266 | 300,266 | `shapes` | +54,386 | +53,987 |

The same first query uses 124,071 operation instructions in `one`, 124,610 in
`shapes` and 124,620 in `maps`; corresponding complete-call cycle deltas are
7,233,088 / 7,233,627 / 7,233,637. Warm opening is 104,534 instructions in all
three. Cold post-upgrade opening is 441,181 instructions and must not be hidden
in the warm samples. The eight-entity subject has 64 total rows rather than
eight: its 156,623 first-query instructions include a larger physical collection
and metadata, so that increase is not attributed solely to generic code.

The small additional shape/map deltas support the current shared-execution
boundary for those inputs, but do not establish acceptable entity growth.
The same-build direct control adds 36,136 bytes across seven entities: about
5,162 bytes each before fluent queries. With the eight fluent shapes, growth is
54,386 bytes, about 7,769 each. The difference of slopes is 18,250 bytes, or about
2,607 additional bytes per entity associated with fluent reachability. These
totals include compiler layout, codecs, metadata, typed boundaries and fixture
dispatch; they are not isolated removable ownership totals.

This historical run used a roughly 2 KB per-entity objective and a roughly
4 KB comparison ceiling. IcyDB's frozen
[0.251 investigation](https://github.com/dragginzgame/icydb/blob/6d421e3601a3d71e42af23ea5fe6b168cb6ef2ac/docs/design/archive/0.251-runtime-and-entity-codec-wasm-reduction/0.251-status.md#codec-baseline)
records a 2 KiB objective and 4,451-byte reachable result after post-link shrinking;
its older compiler, different workload and separate 8 KiB gate do not redefine
the comparison used in that run. The measured slope exceeded its budget.

A separate symbol-preserving diagnostic shows shared planning/execution alongside
eight typed `fetch` wrappers and a large dispatch body containing inlined typed
operations. This directs the next experiment toward typed wrappers and inlining,
not a new schema registry or removal of integrity checks. The diagnostic code
section did not match the measured stripped build byte-for-byte, so its function
sizes are not used to partition the release delta or promise savings. No product
optimization was introduced by that initial measurement-only increment.

### Shared fluent boundaries (0.18)

Move predicate, clause, index-prefix and order construction from `Query<E>` onto
its existing `Request`. Keep allocations and loops outside entity-specialized
inlining. `fetch` and `fetch_as` share one private boundary for schema admission,
planning, execution and request disposal; final result decoding remains typed.
This retains one request representation and one executor, without a public dynamic
frontend, callback table, prepared handle, cache or stored-format change. Limits,
clause order and cursor/job bindings are unchanged.

The same six-subject workload passes with these retained changes, before the
direct-traversal reduction below:

| Subject | Total Wasm | Code bytes | Total change | Code change |
| --- | ---: | ---: | ---: | ---: |
| `direct` | 231,075 | 209,645 | 0 | 0 |
| `direct-entities` | 267,211 | 245,320 | 0 | 0 |
| `one` | 268,973 | 245,400 | +290 | +289 |
| `shapes` | 270,389 | 246,796 | +509 | +517 |
| `maps` | 272,180 | 248,587 | +507 | +515 |
| `entities` | 320,305 | 296,318 | -3,961 | -3,948 |

The entity slope falls from 54,386 to 49,916 bytes across seven added entities:
7,769 to 7,131 bytes each, an 8.2% reduction. Direct typed paths still account for
5,162 bytes per entity; fluent-associated incremental growth falls from 2,607 to
1,969 bytes. The one-entity fixed cost increases slightly in exchange for sharing
across entities. This is progress, not satisfaction of the 2 KB objective / 4 KB
working comparison ceiling.

Every sampled warm fluent operation uses fewer instructions and cycles than the
initial baseline: 261–1,662 fewer operation instructions and 299–1,662 fewer cycles.
For the first query, `one` / `shapes` / `entities` measure 123,652 / 124,063 /
155,848 work instructions and 7,232,631 / 7,233,042 / 7,274,328 complete-call cycles.
The direct controls remain byte-identical. The six-subject result/upgrade checks,
79 native query tests, 68 retained-job tests, focused Wasm projection/cursor/
refusal and bounded-sort/upgrade regressions pass. These remain workload-specific
measurements, not a matched IcyDB performance comparison.

This adapts IcyDB `6d421e3`'s concrete prepared-read boundary lesson from its 0.250
exact-key reduction: share admission/execution and retain only final Rust conversion
at the typed edge. IC DB needs neither IcyDB's binding/catalog reconciliation nor
its prepared public facade; it already owns the required request and encoded result.
An additional concrete `get` lookup candidate was rejected: only about 42 bytes
less per added entity, with a one-entity read cost increase. Direct lookup remains
unchanged. No diagnostic-only candidate or alternate runtime route remains.

This stage is preserved under `target/evidence/0.18/query-growth-request-boundary/`.
The initial baseline, fetch-only intermediate and rejected lookup candidate are
also preserved under `target/evidence/0.18/`; their names identify the experiment.

### Shared direct traversal (0.18)

Primary pages and index-prefix reads now share their storage-advancement steps
across entities. Index-prefix admission also has one concrete boundary. Resolve
the admitted primary-key type once per operation; retain typed row decoding,
physical-key agreement and full index-entry validation at the caller. Each step
handles one row: no extra page buffer, callback executor, cache, supplier-specific
layout assumption, public API or durable representation is added. This continues
the IcyDB boundary lesson above rather than importing its prepared-query facade.

Against the preceding shared fluent boundaries, the same six-subject workload gives
the following intermediate result, before shared typed page conversion:

| Subject | Total Wasm | Code bytes | Total change | Code change |
| --- | ---: | ---: | ---: | ---: |
| `direct` | 231,828 | 210,395 | +753 | +750 |
| `direct-entities` | 262,110 | 240,219 | -5,101 | -5,101 |
| `one` | 269,708 | 246,132 | +735 | +732 |
| `shapes` | 271,130 | 247,534 | +741 | +738 |
| `maps` | 272,921 | 249,325 | +741 | +738 |
| `entities` | 315,316 | 291,326 | -4,989 | -4,992 |

The combined entity slope falls from 7,131 to 6,312 bytes each (11.5%); direct
paths fall from 5,162 to 4,326. Relative to the original 7,769-byte slope, the two
retained reductions remove 18.8%. The one-entity fixed-cost increase is explicit;
the combined result still exceeds the 4 KB working ceiling and 2 KB objective.

All six sampled warm direct calls use 356–465 fewer instructions and cycles.
Post-upgrade direct controls improve by 194/461 instructions and cycles for one/
eight entities. Fluent/mapping costs remain within two instructions and cycles of
the preceding measurement (one mapping case adds two); accept that tiny movement
with the measured size reduction, without claiming a fluent speedup from this
change. Opening-stage counts are unchanged. These are selected read costs, not
a new full-application write-performance comparison.

A buffered primary-page candidate was rejected for extra allocation and roughly
1,500 additional direct-read instructions. Per-row key-type lookup and consuming
supplier entries by value also measured worse than the retained combination.
No alternate product path from these trials remains. The 38 native record/key
tests and focused Wasm records/message-boundary regression pass, including
corruption, ownership, index consistency, reopening and rollback checks; the
six-subject composition workload also passes its result and upgrade assertions.

This stage is preserved under `target/evidence/0.18/query-growth-shared-traversal/`.
The preceding baseline and discarded experiments are retained under
`target/evidence/0.18/query-growth-*`; evidence is local and does not imply a
release or a matched IcyDB performance comparison.

### Shared typed page conversion (0.18)

Keep the existing typed `QueryPage::decode_entities` loop out of caller inlining.
This removes repeated result-conversion code while preserving typed decoding,
page metadata, decode errors and maintenance source-page behavior. It adds no
representation, callback, framework, schema attribute or durable change.
Macro-generated codecs and key extraction remain unchanged.

| Subject | Current total Wasm | Current code bytes | Total change | Code change |
| --- | ---: | ---: | ---: | ---: |
| `direct` | 231,828 | 210,395 | 0 | 0 |
| `direct-entities` | 262,110 | 240,219 | 0 | 0 |
| `one` | 269,820 | 246,243 | +112 | +111 |
| `shapes` | 271,140 | 247,543 | +10 | +9 |
| `maps` | 272,931 | 249,334 | +10 | +9 |
| `entities` | 311,674 | 287,683 | -3,642 | -3,643 |

The seven-added-entity delta falls from 44,186 to 40,534 raw bytes: 6,312 to
5,791 bytes per entity, another 8.3% reduction. Direct growth remains 4,326;
the fluent-associated difference of slopes is now 1,465 bytes. The result is
25.5% below the initial 7,769-byte slope but still exceeds the 4 KB ceiling.
These equivalent three-Nat64-field entities do not establish a heterogeneous
application's per-entity cost.

Explicit tradeoff: the shared conversion adds 18 instructions/cycles to each
sampled multi-shape fluent operation, and 201 in the single-shape build (about
0.16% of operation instructions). Retain that small cost for the measured size
reduction; this change is not a query speedup. Direct reads and opening stages
are unchanged. The driver now records first/eighth inserts and a read followed
by replacement after the existing query samples. Both baseline and candidate
give identical measured insert and read/replace work/cycles in all six variants.
The read/replace figure sums two IC calls, including their transport/open costs
in cycles; it is not one atomic transaction or a client-side timing measurement.

IcyDB's 0.251 codec investigation cautioned that apparent source duplication may
already be compiler-shared. Separate no-inline probes of generated row decoding
and key extraction produced byte-identical artifacts here; outlining batch append
also saved no bytes. Remove all three hints. Consuming raw page buffers while
decoding measured worse than the retained borrowed loop and was discarded too.
No new generic decoder or binding/ordinal machinery was imported from IcyDB.

Two further candidates were measured and discarded. Outlining request defaults
saved 553 raw bytes in the eight-entity build but added 21 in the one-entity
eight-shape build: only 82 bytes per entity, with 15–218 extra sampled fluent
instructions/cycles. Moving the existing managed-time check into shared batch
append saved 224 raw bytes in the eight-entity build but added 28 in the
one-entity eight-shape build: 36 bytes per entity. Sampled inserts added 72
instructions/cycles, while read/replace improved by 14. These small gains do not
justify retaining the hints or moving validation. Both six-subject Wasm runs
passed; the batch candidate also passed 53 native managed/record/copy tests.
That stage retained 5,791 bytes per entity, with no constructor or batch
admission change. Trial evidence is under `query-growth-request-default` and
`query-growth-rejected-batch-admission` in the local 0.18 evidence directory.

The retained boundary passes 79 native query, six maintenance and 13 schema-copy
tests, plus the six-subject Wasm result/upgrade/write comparison and focused Wasm
sparse-page, projection, refusal and upgrade regression. Product/driver Clippy
and formatting checks pass. No discarded hint or consuming-loop path remains.

Current artifacts, hashes, source inputs and results stay under
`qualification/target/evidence/query-growth/`. The baseline with extended write
measurements and discarded probes are retained under `target/evidence/0.18/`.

### Deeper specialization investigation (0.18)

The follow-up investigates whether the remaining growth is a private boundary
problem or requires changing schema authoring, codecs or durable contracts.
Diagnostic builds retain symbol names with `-Cstrip=none -Cdebuginfo=0`.
Their concatenated non-custom Wasm sections match the measured stripped builds
byte for byte, so symbol attribution applies to the actual baseline executable,
not a differently optimized debug build. The one/eight core hashes are
`a00c5cde04e2cf126bd6d4ed2c24da25ac54da8678315a49b0a7b419347bb540` and
`992712c3aea50c366ad9ea9d7d902339233b752cdef77c745c1baff72e2b8b56`.

| Baseline growth from one to eight entities | Bytes |
| --- | ---: |
| Application operation wrappers, including inlined database work, plus commit | 36,113 |
| Typed `Query::fetch` functions | 2,225 |
| Typed revision access | 854 |
| Other code, including shared execution/admission and layout changes | 948 |
| Non-code sections | 394 |
| Total | 40,534 |

Commit is inlined into the one-entity operation wrapper but outlined once in the
eight-entity artifact; those owners must be counted together. The 36,113 bytes
are neither pure application overhead nor automatically removable. The uniform
fixture has one named encoder, decoder and row-info body each, totaling 794
bytes in either build. Named-leaf sharing does not exclude inlined copies;
the earlier decoder/key-extraction experiments separately found no saving.
All eight 314-byte `fetch` bodies differ only in the embedded schema-address
operand. This is direct evidence of specialization at the typed boundary.

A diagnostic fixture splits write, exact-read, primary-page, index-page and
fluent wrappers into separate non-inlined functions. All six result/upgrade/write
subjects pass, but combined growth rises to 6,035 bytes per entity. Its largest
delta families are fluent call sites (10,626 bytes), writes plus shared commit
(8,052), indexed reads/conversion (7,411), primary pages/conversion (5,654),
host dispatch (3,015) and exact reads/conversion (3,010). These explain where to
investigate; they are not additive savings or a reason to weaken the fixture.

A matched mixed-width control changes only `amount` to two entities each of
Nat64, Nat128, Int64 and Int128, with correctly typed operands and the same
positive test values/result oracle. Its eight-entity artifact is 316,433 raw /
291,996 code bytes versus the matched uniform control's 312,167 / 288,176.
The raw slope rises from 5,851 to 6,460 bytes per entity, another 609 bytes.
This includes necessary layout/operand conversions and does not establish costs
for owned text, containers, aggregate outputs or Canic. The matched control
differs slightly from the original fixture because it constructs typed operands.

A disposable product prototype moves the existing streaming primary-page
conversion loop behind a private function boundary, retaining range admission,
key/row agreement checks, decoding and continuation. It adds no raw-page buffer,
allocation, callback, public API or durable representation. The original fixture's
slope falls from 5,791 to 5,503 bytes per entity; the mixed-width slope falls from
6,460 to 6,247. Both six-subject Wasm runs and 38 native record/key tests pass.
Sampled inserts add 66–72 instructions/cycles and direct page calls add 72; the
two-call read/replace journey adds 144. Inserts include page readback, so this
does not isolate commit cost. This prototype is not retained as a new baseline.

A second disposable prototype carries the existing static schema reference in
the private `Query` value and passes it to `fetch`/`fetch_as`, instead of embedding
`E::SCHEMA` at those terminals. Admission still occurs at execution; the reference
is not a new catalog, cache or public dynamic-query API. The eight named `fetch`
bodies merge into one 320-byte body. Its symbol-bearing executable sections again
match the stripped artifact exactly (SHA-256
`d363e01452675c4226462cdb0fc25fe01865bb4fd3cb5c6a1401e53ce2dab820`).
The original fixture's one-entity eight-shape build grows to 271,794 raw / 248,153
code bytes, while the eight-entity build falls to 309,554 / 285,570: a slope of
5,394 raw bytes per entity. Direct-only builds are unchanged. All six Wasm
subjects pass. Sampled eight-entity fluent calls add 6–10 instructions/cycles;
one-entity multi-shape calls add 222–554, and single-shape calls add 316.
The one-entity fluent builds also add 46–48 instructions to sampled inserts and
92–96 to the two-call read/replace journey through changed code layout, despite
unchanged write code. This is not a uniform performance improvement. The added
transient pointer and effects on other aggregate terminals require a cohesive
design and broader qualification before adoption. This prototype is removed too;
the two prototype savings must not be added together.

This follows frozen IcyDB `6d421e3`'s
[operation-wrapper investigation](https://github.com/dragginzgame/icydb/blob/6d421e3601a3d71e42af23ea5fe6b168cb6ef2ac/docs/design/archive/0.250-generated-entity-specialization-reduction/0.250-landing-slice-6-receipt.md):
generic operation wrappers can dominate generated codec leaves, and symbolic
size attribution is not an additive savings estimate. No IcyDB implementation,
descriptor framework or supplier-specific layout is imported. Local artifacts,
source controls, section checks and diagnostic scripts are under
`target/evidence/0.18/attribution/`; these are experiments, not new product tools.

### Admitted descriptors at typed read boundaries (0.18)

Retain the follow-up that returns the existing validated entity descriptor from
`Schema::admits` and passes it into the typed exact-read, primary-page and
index-prefix bodies. Admission still checks logical identity, fields, indexes
and the complete reachable type graph before any read. The index-key helper no
longer repeats admission or takes an unused database receiver. Public methods,
key/row agreement, index validation, decode errors and continuation are unchanged.
There is no cache, prepared public handle, extra page buffer, callback, new
representation or durable-state change.

The important difference is where metadata comes from. Merely moving static
`E::SCHEMA` arguments into private helpers let the compiler propagate their
addresses and specialize the bodies again. A borrowed two-pointer reader context
did not prevent that either. Execution-only query request objects shared code
but added request-movement/cleanup costs; borrowing reduced some of those costs
without improving the tradeoff sufficiently. Remove those prototypes. Passing
the descriptor returned by actual admission shares the direct read bodies
without retaining any of the experimental context types or query changes.

| Subject | Previous raw / code bytes | Retained raw / code bytes | Raw / code change |
| --- | ---: | ---: | ---: |
| `direct` | 231,828 / 210,395 | 232,564 / 211,125 | +736 / +730 |
| `direct-entities` | 262,110 / 240,219 | 252,087 / 230,193 | -10,023 / -10,026 |
| `one` | 269,820 / 246,243 | 270,311 / 246,732 | +491 / +489 |
| `shapes` | 271,140 / 247,543 | 271,631 / 248,032 | +491 / +489 |
| `maps` | 272,931 / 249,334 | 273,422 / 249,823 | +491 / +489 |
| `entities` | 311,674 / 287,683 | 301,690 / 277,695 | -9,984 / -9,988 |

Combined raw growth falls from 5,791 to 4,294 bytes per added entity (25.8%);
direct growth falls from 4,326 to 2,789. The combined ceiling remains unmet.
Symbol-bearing executable sections match the retained eight-entity artifact
exactly, SHA-256
`6cf0cae148f5a35bbc07b973f62b607573bc02efae5238cf6f30fa34e40284c5`.
There is one named typed exact-read body (336 bytes), primary-page body (796)
and index-prefix body (866) for all eight uniform entities. This demonstrates
sharing for these codecs/layouts, not identical costs for arbitrary entity types.

The final mixed-width control also passes. Its one-entity eight-shape build is
271,704 raw / 248,105 code bytes and its eight-entity build is 307,927 / 283,483,
down from 271,213 / 247,616 and 316,433 / 291,996 respectively. Mixed raw growth
falls from 6,460 to 5,175 bytes per entity (19.9%). This remains a controlled
integer-width comparison, not an owned-container or aggregate-output workload.

Matching one/eight named builds attribute the remaining 29,663 code-byte delta
to operation wrappers plus shared-commit inlining (25,670), typed fluent fetch
(2,225), revision access (931) and other code/layout effects (837). As before,
the combined wrapper/commit owner includes inlined database work; it is not
25,670 bytes of removable application overhead. Direct-read bodies now share,
so further work should investigate the remaining terminal/conversion boundaries.

Explicit retained tradeoff: sampled first inserts add 44–98 work instructions;
eighth inserts save 62–116. These operations include readback. Direct reads save
67–120 work instructions, and fluent calls save 82–896 instructions/cycles.
The complete two-call read/replace journey ranges from 70 fewer to 44 more work
instructions. Total cycles mostly follow work, but the standalone one-entity
direct build increases by 138 cycles per sampled read and 456 per read/replace
pair; its opening costs also change. Keep those increases explicit rather than
calling every operation faster. The measured size reduction justifies this small
cost; it does not establish general write-performance or heterogeneous parity.

The native regression extends compact-handle collision refusal to primary pages
and index reads, and confirms that an equivalent renamed Rust type still reads
through the admitted descriptor. This applies IcyDB's concrete prepared-read
boundary lesson using IC DB's existing compiled schema; no historical binding
catalog or runtime registry is copied. Diagnostic alternatives and retained
artifacts stay under `target/evidence/0.18/terminal-boundaries/`.

Qualification passes 136 focused native record/key/query/maintenance/copy tests,
both six-subject Wasm composition controls, 11 Wasm query and 24 Wasm record
regressions, and the installed-console regression. The console initially retained
an obsolete expectation that unindexed `order_by amount` must fail; replace it
with the supported sorted result and an insufficient-work refusal. Its focused
rerun passes. Product/driver Clippy, formatting and local-link checks pass.
The original fixture and fluent query implementation are restored; only the
admitted-descriptor read change and applicable regression corrections remain.

### Projection decoding and admitted revision reads (0.18)

Retain a result-type-only boundary for the existing projection decoding loop.
`fetch_as<E, R>` still performs the same admission/execution, then delegates to
`QueryPage::decode_projection<R>`. This avoids carrying the source entity type
through output decoding. Byte validation, decoder completion, error propagation
and page metadata are unchanged. No result abstraction, callback or alternate
codec is introduced. This applies the same measured conversion-boundary lesson
as entity pages, rather than importing IcyDB's codec descriptor machinery.

A disposable matched fixture replaces entity fetches with full-field projections
into one shared named record; source entities, predicates, ordering, application
maps, writes, independent tuple expectations and upgrade checks stay the same.
This isolates repeated use of one output shape across entities. It does not
measure different output-record counts, rich projected types or aggregate outputs.
Both controls include the revision-read cleanup described below.

| Projected subject | Before raw / code bytes | After raw / code bytes | Raw / code change |
| --- | ---: | ---: | ---: |
| One entity, one shape | 271,228 / 247,648 | 271,342 / 247,761 | +114 / +113 |
| One entity, eight shapes | 272,640 / 249,040 | 272,662 / 249,061 | +22 / +21 |
| One entity, mapping closures | 274,449 / 250,849 | 274,471 / 250,870 | +22 / +21 |
| Eight entities, eight shapes | 308,620 / 284,621 | 304,932 / 280,935 | -3,688 / -3,686 |

Projected raw growth falls from 5,140 to 4,610 bytes per entity (10.3%). In the
eight-entity build, sampled projected queries save 37–96 instructions/cycles.
Retain the opposite small fixed-cost tradeoff in the one-entity builds: +20 per
multi-shape/mapping query and +203 for the single-shape query. Direct reads,
inserts and complete read/replace costs are unchanged by projection outlining.
The named artifact's executable sections match the stripped eight-entity build
exactly (SHA-256
`10ad4a720e0c25742b7e4be9f73c072d4f6c6f094f7f11cba3c2616f97e169a5`),
with one shared projection-decoding body and its iterator helper.

Also retain the simpler public `revision` path: use the entity ID returned by
schema admission and call the existing revision reader, avoiding a second entity
membership lookup. ID-only internal callers retain their membership checks.
This saves 27 sampled read instructions/cycles, 30 on inserts and 57 on the
two-call read/replace journey. It adds 6–8 raw/code bytes to one-entity builds
and 35 to eight-entity builds. This is a small runtime/simplicity tradeoff, not a
Wasm saving. The ordinary entity-query slope is consequently about 4,298 bytes,
slightly above the preceding 4,294-byte result; the 4 KB ceiling remains unmet.

A separate entity-fetch prototype moved admission into typed terminals and
passed its descriptor to a shared typed helper. It reached 4,057 raw bytes per
entity but added 25–1,117 sampled fluent instructions/cycles. Remove it: the
additional request/error handling is a poor tradeoff for this size reduction.
No changed builder layout or prepared query object remains. Local controls,
source variants, artifacts and costs are under `target/evidence/0.18/fluent-terminals/`.

The final ordinary entity-page artifacts are 271,637 raw / 248,038 code bytes for
one entity with eight shapes and 301,725 / 277,730 for eight entities. The final
mixed-width control is 271,710 / 248,111 and 307,962 / 283,518 respectively,
about 5,179 raw bytes per added entity. Those controls use ordinary entity pages;
the separate projection fixture establishes only the shared uniform output case.

Qualification passes both matched six-subject projection runs, the final uniform
and mixed-width entity-page runs, 134 focused native record/query/maintenance/copy
and revision-invalidation tests, and 11 Wasm query regressions including projection
and upgrade behavior. Product Clippy, formatting and local-link checks pass.
The original fixture is restored; the only retained product changes in this
increment are the result-type decoding boundary and duplicate revision-lookup
removal. No experimental entity-fetch helper or request context remains.

### Ordered buffer for bounded sorting (after 0.26.5)

`make m2-sort-costs` compares the records measurement canister on 0.26.5
with successive changes to bounded selection. All four builds passed the same results, resource
refusals and upgrade checks. Selected 511-row query costs in IC instructions:

| Query | 0.26.5 | Ordered buffer | With cutoff | Reused key buffer |
| --- | ---: | ---: | ---: | ---: |
| Category ascending, amount descending, limit 32 | 15,579,060 | 9,795,345 | 9,577,935 | 8,937,810 |
| Same order, limit 1 | 8,452,339 | 8,465,599 | 8,458,208 | 7,869,354 |
| Descending category DISTINCT, two categories, limit 2 | 7,028,999 | 7,126,034 | 7,045,260 | 6,853,640 |
| Descending category DISTINCT, high cardinality, limit 32 | 9,202,068 | 7,796,583 | 7,510,851 | 7,332,604 |

Measurement Wasm went from 1,196,392 to 1,191,542 bytes, then to 1,191,637
with the cutoff and 1,191,459 with key-buffer reuse. Across the 55 measured calls,
the largest instruction increase from the cutoff build was 0.58% for a post-upgrade
amount sort with one qualifying row in 511 candidates (6,739,000 to 6,777,771).

Reusing the scanner's field-offset table across candidates took the same top-32
query from 8,937,810 to 8,778,696 instructions. The filtered sort that examined
511 rows and returned none went from 6,725,827 to 6,566,713. The largest increase
across the 55 calls was six instructions on a single-row lookup. Measurement
Wasm grew by 14 bytes to 1,191,473.

### Expanded sorting costs and direction admission (0.18)

Re-run the unchanged six-subject `make m2-query-growth` fixture after per-field
directions, bounded winner selection and sorted DISTINCT. Compiler, profile,
feature trees and fixture sources match the earlier ordinary entity-page run.
The tooling/driver lock updates do not alter the measured Wasm dependency graph.
This measures their combined reachable cost, not each feature independently.

| Subject | Earlier raw / code bytes | Final raw / code bytes | Change raw / code |
| --- | ---: | ---: | ---: |
| Direct, one entity | 232,572 / 211,133 | 232,575 / 211,136 | +3 / +3 |
| Direct, eight entities | 252,122 / 230,228 | 252,125 / 230,231 | +3 / +3 |
| One fluent shape | 270,317 / 246,738 | 272,543 / 248,766 | +2,226 / +2,028 |
| Eight fluent shapes | 271,637 / 248,038 | 273,862 / 250,065 | +2,225 / +2,027 |
| Mapping closures | 273,428 / 249,829 | 275,653 / 251,856 | +2,225 / +2,027 |
| Eight entities and shapes | 301,725 / 277,730 | 303,960 / 279,751 | +2,235 / +2,021 |

The increment is predominantly shared. Raw growth per added entity moves from
4,298.3 to 4,299.7 bytes; code growth moves from 4,241.7 to 4,240.9. The roughly
4 KB working ceiling remains unmet. Total/code bytes use the existing validated
Wasm artifact reader; no post-link optimizer or changed build recipe is involved.

The first run exposed 1,074–1,227 extra instructions on common ordered reads.
Avoid proving fixed fields when directions already agree: skip the uniform
ascending case, and inspect equality only for terms disagreeing with the primary
direction. Also skip primary-field name lookup when no direction bit is set.
These checks use the existing request bits; no cached proof or planner object is
added. The refinement costs 21 raw/code bytes per fluent artifact and saves
913–1,073 instructions on the affected ordered shapes relative to that first run.

| Warm workload | Earlier work instructions / call cycles | Final work instructions / call cycles | Change |
| --- | ---: | ---: | ---: |
| One entity, primary order | 123,497 / 7,232,476 | 123,658 / 7,232,637 | +161 / +161 |
| One entity, complete sort | 159,589 / 7,268,513 | 157,771 / 7,266,695 | -1,818 / -1,818 |
| Eight entities, primary order | 155,622 / 7,274,102 | 155,776 / 7,274,256 | +154 / +154 |
| Eight entities, complete sort | 192,253 / 7,310,733 | 190,476 / 7,308,956 | -1,777 / -1,777 |

Retain the measured tradeoff for the broader query contract: sampled non-sort
queries still add 125–161 instructions/cycles against the earlier baseline.
Direct reads, inserts and complete read/replace journeys are unchanged in these
samples. The sort selects two results from eight scalar rows; it does not measure
511-row execution costs, rich-key worst cases, DISTINCT execution or Canic.
Frozen IcyDB's uniform-order contracts and bounded-selection regressions inform
the proof obligations; no normalized order object or heap-index machinery is copied.

Raw before/expanded/intermediate/final artifacts, source receipts and logs are
preserved under `target/evidence/0.18/sorter-growth/`, including `comparison.json`.
The final six-subject run passes entity isolation, all reachable query/map oracles,
warm calls and cold upgrade checks. The existing native query and Wasm sorting
checks cover mixed directions, fixed fields, live cursors and bounded DISTINCT.

### Bounded sorting execution envelope (0.18)

The 0.26.5 development SQLite fixture orders a direct optional Decimal member
after reopen. Missing parents, missing members, equal prices and mixed directions
are checked against SQLite's nullable integer cents. The PocketIC workload below
continues to exercise the shared sorter on top-level fields across upgrade.
Compared with the 0.26.4 run, the complete measurement Wasm grew from 1,190,701
to 1,194,068 bytes with nested filtering and ordering included. The pre-upgrade
511-row mixed-direction top 32 took 15,575,307 instructions (previously
15,536,196). These figures describe the fixture as a whole. They do not measure
nested Decimal traversal cost or per-entity growth.

#### Typed column listing on PocketIC (0.27.3)

Run `make m2-column-listing` after `make m0-setup`. The probe uses product
revision `23da0ce` and seven optimized builds of the same canister. The four
single-shape builds isolate the choice of terminal. The three cumulative builds
also let the caller select among the included shapes at runtime.

Each build installs 24 ULID-keyed rows with a 512-byte Blob, repeated ranks and
a `(phase, rank, id)` index. A query selects one phase and orders by rank then ID,
with a two-row page and a four-candidate work allowance. The sparse variant
also filters on an unindexed Boolean. SQLite supplies the candidate order,
membership and expected field values. The driver follows actual cursors and
checks rows, page boundaries, owner fetches, database output bytes and exhaustion.
The phase listing returns 18 rows over ten calls, including its final empty
call. The sparse listing returns ten rows over seven calls, including an empty
first page with a continuation. Each listing examines 18 candidates and fetches
18 owners across its pages for every output shape.

| Output reachable in single-shape build | Wasm bytes | Code bytes | Phase instructions | Sparse instructions | Phase / sparse output bytes |
| --- | ---: | ---: | ---: | ---: | ---: |
| Entity | 323,147 | 297,532 | 2,592,268 | 2,381,471 | 9,684 / 5,380 |
| Named ID record | 321,425 | 295,717 | 2,582,593 | 2,378,260 | 288 / 160 |
| Typed ID | 321,507 | 295,892 | 2,581,759 | 2,418,911 | 288 / 160 |
| Typed (ID, score, rank) | 322,384 | 296,684 | 2,660,879 | 2,429,940 | 360 / 200 |

| Reachable outputs in the same canister | Wasm bytes | Incremental bytes |
| --- | ---: | ---: |
| Entity | 323,147 | — |
| Add named ID | 325,243 | +2,096 |
| Add typed ID | 327,079 | +1,836 |
| Add typed tuple | 329,754 | +2,675 |

Instruction totals sum each query from fluent construction through typed page
materialization. Each call reopens the database before starting the meter.
Cursor serialization, conversion to a common test reply and transport are outside
the meter. Output bytes are the encoded fields charged by the database. Wasm
figures include the endpoint and test reply code. Cumulative differences depend
on which terminals are already linked and include dispatch. These measurements
support using typed selection for this listing. Attributing a fraction of its
instruction cost to owner validation would require a separate measurement.

The same target checks cursor reuse across two builds with identical schemas.
The scalar-only build issues an ID cursor after four candidates and zero matches.
After upgrading to the build with all four projections, the driver tries that
cursor with the entity, named ID record and tuple. Each must return an
`InvalidCursor` error from the engine, which this fixture reports as a trap.
The original scalar projection must then resume from that cursor and match
every remaining SQLite page through exhaustion.

#### Direct record member growth and read cost (0.26.5 development)

The pre-index baseline for `make m2-nested-path-costs` used three release builds of one fixed schema
with four record fields. A runtime selector chooses a compiled field path. All
builds expose the same endpoint and use the same fluent query terminal.

| Reachable nested paths | Total Wasm bytes | Code section bytes |
| ---: | ---: | ---: |
| 1 | 312,848 | 286,493 |
| 8 | 312,973 | 286,506 |
| 32 | 313,342 | 286,523 |

The driver checked all selectors plus a flat control in each installed build.
All queries run against the same 24 rows. The driver checks the ordered IDs
for each operation, including single-match equality.
PocketIC instructions cover query construction through entity materialization,
excluding database opening, endpoint transport and reply construction.

| Field in the 32-path build | Filter | Sort | Filter and sort |
| --- | ---: | ---: | ---: |
| Flat scalar | 843,427 | 908,655 | 873,747 |
| First scalar in record | 846,032 | 915,500 | 881,589 |
| Last scalar after seven scalars and an eight-item list | 928,641 | 998,109 | 992,103 |

The combined query reads the selected member during filtering and again when
constructing sort keys for qualifying rows. At the last member it costs 13.6%
more than the flat control. This experiment varies caller paths on one entity.
Additional entity codecs, physical indexes and deeper traversal need their own
measurements.

A fourth build adds one ordinary index on the flat scalar to the 32-path fixture.
That scalar equals the first nested member on every row. Both builds contain
the same endpoints. The indexed Wasm is 318,861 bytes (+5,519), including
291,969 code bytes (+5,446). This is the first physical secondary index in this
fixture, so the delta includes code made reachable by its first use.

| Operation | No index, instructions | One flat index, instructions |
| --- | ---: | ---: |
| Exact flat lookup, one match | 724,464 | 206,983 |
| Insert 24 rows | 4,304,032 | 8,139,048 |
| Replace all 24 rows, changing every indexed value | 4,847,114 | 15,009,623 |
| Delete all 24 rows | 4,975,160 | 9,724,703 |

Write counts cover row construction where applicable, batch preparation and
commit on an opened database. Separate calls reopen the store and verify the
changed and deleted results through both the flat and nested fields. These
costs qualify ordinary index maintenance. The separate probe below changes the source of the physical key.

**Declared member index.** The five-build measurement from `make m2-nested-path-costs`
adds a real index on `one.h`. The schema, endpoint set, 32 reachable paths
and 24 rows match the flat-index control. Each equality lookup returns the
same ID; the last member's threshold accounts for its distinct stored values.

| Measurement | No index | Flat index | Last-member index |
| --- | ---: | ---: | ---: |
| Total Wasm bytes | 314,511 | 320,057 | 320,065 |
| Code section bytes | 287,657 | 293,130 | 293,138 |
| Exact lookup on the last member, instructions | 809,570 | 824,533 | 219,978 |
| Insert 24 rows | 4,304,032 | 8,139,672 | 8,176,920 |
| Replace 24 indexed values | 4,856,618 | 15,025,055 | 15,208,319 |
| Delete 24 rows | 4,984,664 | 9,739,511 | 9,888,647 |

Against the pre-index baseline above, shared implementation growth was 1,169
Wasm bytes on the 32-path build without an index. Going from one path to 32
still added 494 total bytes and 30 code bytes. The flat index's own exact lookup
used 206,926 instructions in that equality-only run.

**Optional parent (0.27.3 development).** A sixth build of the same PocketIC fixture
indexes `one.h` under an optional parent. Eight of 24 parents are absent. The
replacement batch sets eight parents, clears eight and changes the remaining eight.
Every measured read reopens the store before starting its instruction meter.
The ascending indexed range returns IDs 22 and 23 before replacement, then 21 and 22.
The absence query returns the eight expected IDs after each write and none after deletion.

| Measurement | Required parent | Optional parent |
| --- | ---: | ---: |
| Uncompressed Wasm bytes | 333,224 | 334,251 |
| Code-section bytes | 305,840 | 306,850 |
| Indexed range returning two rows, instructions | 342,175 | 344,064 |
| Replace 24 rows, instructions | 15,237,758 | 15,147,585 |

These are complete fixture builds. The optional build constructs a different mix of
rows and executes different write transitions. The Wasm fixture uses a required Nat16 member. The native SQLite comparison separately
pages an optional Decimal amount under both required and optional price records.
It checks missing records and missing amounts against SQL NULL, including presence
filters, ties, validated counts and one-candidate pages after replacement and reopen.

**Range bounds.** Matched PocketIC member-index builds used the same 24 rows,
schema and caller. Only the shared range code differed. The endpoint measures
query construction through result materialization.

| Member query | Equality-only build | Range-enabled build |
| --- | ---: | ---: |
| Ascending member order, last two matching rows | 2,361,338 instructions | 333,426 instructions |
| Default primary order, eight matching rows | 941,256 instructions | 941,463 instructions |
| Descending member order, ascending ID tie-breaker, eight matching rows | 1,012,918 instructions | 1,045,559 instructions |
| Exact lookup | 219,974 instructions | 220,316 instructions |
| Total Wasm bytes | 320,245 | 320,520 |
| Code section bytes | 293,252 | 293,556 |

The ascending query seeks to the first qualifying entry. The mixed order still
needs a bounded sort and each index candidate requires an owner fetch. The
SQLite check covers inclusive/exclusive limits, tied owners spanning pages,
empty ranges, and a residual comparison on a sibling. With both bounds on the
indexed member, the two-match count examined two entries and fetched zero rows.

**Broader scalar admission.** On the same 32-path Nat16 member-index workload,
admitting the other copyable built-in scalars changed total Wasm from 320,456
to 320,484 bytes and the code section from 293,556 to 293,568 bytes. The
two-match ordered range used 333,426 instructions in both builds. These
figures measure shared code on the existing schema. The native SQLite witness
compares signed Int64 boundaries,
Decimal values against integer cents, and Subaccount order against 32-byte
SQLite BLOBs, including reopen and replacement.

**Bounded Text and Blob members.** The same Nat16 member fixture measured
320,466 Wasm bytes (293,550 code bytes) after adding borrowed member operands.
This was 18 bytes smaller in both measures and the ordered two-match range
again used 333,426 instructions. Two disposable PocketIC variants changed the
last member in each nested record to a two-byte Text or Blob with a leading
zero and a declared 32-byte bound. Both passed the existing read, replacement
and deletion oracle. Exact lookups used 225,846 instructions for Text and
224,077 for Blob. The two-match ordered range used 343,309 and 339,827,
respectively. These are short-value fixture costs.

The SQLite witness also checks Text under binary collation and Blob under byte
ordering in the same multi-index entity. The native key-bound test accepts a
512-byte complete index key for each and checks backing preservation when the
escaped component grows by one byte.

**Named scalar members.** Removing the extra admission restriction changed the
existing Nat16 member fixture from 320,466 to 320,456 Wasm bytes. Its two-row
ordered range still took 333,426 instructions. Two disposable installed builds
used a Nat16 newtype or a unit enum with 56 variants at the last member of the
same record. The enum declarations were in reverse order relative to the key
order. Both builds passed the read, replacement and deletion checks.

| Selected member | Complete fixture Wasm bytes | Exact lookup instructions | Two-match ordered range instructions |
| --- | ---: | ---: | ---: |
| Nat16 | 320,456 | 220,316 | 333,426 |
| Nat16 newtype | 320,481 | 222,169 | 336,253 |
| 56-variant unit enum | 324,522 | 361,694 | 516,511 |

A second run on the same 56-variant fixture removed a duplicate validation
of the enum definition during operand admission. Wasm fell to 324,498 bytes,
exact lookup to 341,724 instructions and the two-match range to 506,526.

Fixture totals include caller code and generated schema. The SQLite witness
compares a Text newtype with a binary-collated column and a boxed unit enum
with its canonical variant names across reopen and replacement. A different
logical enum with identical variant names refuses as an operand. Native schema
admission tests also refuse record, payload-enum and named-list members.

A matched 24-row PocketIC scan used a nested presence filter on a present
64-byte all-zero Blob followed by numeric equality. Skipping comparison-key
encoding reduced instructions from 1,043,234 to 924,306 and grew fixture Wasm
from 315,148 to 315,154 bytes. A separate presence reader reached 915,480
instructions but added 319 bytes over baseline and slowed ordinary nested
reads in this fixture. The engine retains the shared member reader. These
measurements include Blob zero escaping in the original comparison.

Matched release builds of the one-path presence fixture grew from 315,266 to
315,310 Wasm bytes when sorted DISTINCT admission recognized a fixed nested
member. The [SQLite comparison](ic-db-sqlite-reference/tests/nested.rs) exercises
a mandatory equality, a sibling equality, a disjunction and work exhaustion.

A subsequent matched build grew from 315,294 to 315,378 Wasm bytes when the
bounded sorter omitted fixed components. The native sort regression uses a
2,048-byte all-zero Blob: its escaped key alone exceeds 4 KiB. Ordinary and
DISTINCT sorts both complete when equality fixes the Blob, while a varying
oversized key still refuses.

Matched one-path Wasm builds measured 315,346 bytes before and 315,231 after
excluding fixed projected fields from complete DISTINCT comparison keys. A
native regression checks that a fixed 2,048-byte Blob is returned and charged
to output. The SQLite comparison covers a fixed index prefix followed by a
varying projected index field and a nullable projected field outside the index.

Adding a reachable synchronous scalar DISTINCT count to the one-path fixture
gave matched release builds of 333,496 bytes before and 333,507 after sharing
the projected DISTINCT fixed-field proof. The native Blob regression verifies
two varying classes, one fully fixed class, empty input and work exhaustion.

With synchronous grouped DISTINCT count also reachable, matched release Wasm
builds measured 354,788 bytes before and 354,895 after omitting fields fixed
within each group. A 4 KiB encoded Blob group key with two distinct categories
now returns the complete Blob and a count of two. SQLite independently checks
counts for overlapping projections with a fixed index prefix and a nullable
group field.

On a matched 24-row PocketIC primary scan, recording field offsets according
to the accumulator's needs reduced scalar DISTINCT count from 790,994 to
789,456 instructions. The grouped DISTINCT control went from 959,161 to
959,445 and an ordinary filtered query from 924,379 to 924,377. All three
returned the same expected results. Complete Wasm grew from 355,272 to
355,286 bytes. Group output, index verification and span-based predicates
still require offsets; omitting offsets preserves whole-row validation.

On a matched 24-group PocketIC fixture with a three-group output limit, direct
comparison of completed counts reduced count-ranked summaries from 1,247,460
to 1,212,434 instructions. All counts tied and the smallest three group keys
were returned. Ranking by sum returned the three largest sums and went from
1,253,949 to 1,255,839 instructions. The filtered row query and both DISTINCT
count controls kept their instruction counts. Wasm grew from 359,910 to
359,960 bytes. SQLite also checks unequal counts, ties and both directions.

**Disposable physical-key probe.** A separate PocketIC experiment kept the
single-component, nonunique Nat16 index and changed its key source. Typed
inserts and replacements encoded the selected member directly. Stored-row
checks used the existing validated record span and member reader. The nested
builds deliberately stored a different value in the flat field. Each call
reopened the database and the driver checked the returned IDs after inserts,
replacements and deletions.

| Measurement | Flat control | First member | Last member after seven scalars and an eight-item list |
| --- | ---: | ---: | ---: |
| Total Wasm bytes | 318,893 | 319,652 | 319,663 |
| Code section bytes | 291,969 | 292,584 | 292,595 |
| Exact lookup instructions | 206,983 | 208,742 | 212,714 |
| Insert 24 rows | 8,139,048 | 8,139,120 | 8,139,120 |
| Replace 24 indexed values | 15,009,623 | 15,051,887 | 15,147,215 |
| Delete 24 rows | 9,724,703 | 9,766,895 | 9,862,223 |

All builds used the flat index's name and schema identity to isolate extraction.
This also allowed a negative control. Switching from the first-member writer
to the last-member reader produced `Corrupt` on an existing owner. Stable
memory was identical after the refusal, and restoring the first-member reader
returned the expected ID. A product declaration must fingerprint the actual
member path and refuse an incompatible reopen before ordinary access. The
numbers include fixture code and exclude general schema admission, automatic
path selection and optional-member indexing.

`make m2-sort-costs` builds the records host with `query-measurements` and runs
the existing independent sorting oracle through `measured_query`. The wrapper
calls the exact console query function; no second executor or input fixture is
introduced. Its instruction interval includes open, admission, scanning,
selection, final sorting and display conversion, but excludes transport decoding
and encoding. Cycle deltas cover the complete update. This measures reads inside
an update, not replicated-query billing or an isolated comparator. Every measured
call, including refusals, preserves all stable-memory bytes.

Rust 1.100.0, the qualification release profile and current locked dependencies
produce 984,844 raw / 934,955 code-section bytes for this broad qualification host
(SHA-256 `72d22ea4dde18b9964ca91a12f16e9135af83814d552eae77710d87a911536d3`).
That is a measurement artifact identity, not the library's Wasm footprint or a
new comparison against IcyDB. The wrapper is absent from the normal CLI artifact;
the same regression checks the export boundary and ordinary query results there.

All rows have Nat64 ID, category and amount. Amounts increase with ID; category
alternates. Work 512 admits 511 candidates plus exhaustion. Selected pre-upgrade
warm observations are:

| Operation over 511 rows | Instructions | Complete-call cycles |
| --- | ---: | ---: |
| Mixed category ascending / amount descending, retain 1 | 6,581,565 | 13,712,066 |
| Same order, retain 32 | 13,859,773 | 21,113,724 |
| Sorted DISTINCT, two repeated categories | 5,774,489 | 12,879,692 |
| One qualifying final row | 5,106,561 | 12,204,290 |
| No qualifying rows | 5,098,469 | 12,192,280 |
| Refuse work 511 without observing exhaustion | 5,537,510 | 12,622,423 |
| Refuse 511 output bytes for 32 16-byte results | 9,973,873 | 17,060,809 |

After upgrade, the first two-value DISTINCT call includes reopening and uses
7,130,830 instructions / 14,237,848 cycles. Subsequent mixed-order 32-row selection
uses 13,861,051 / 21,114,979. A later dataset retaining exactly 32 distinct categories
uses 8,397,483 / 15,578,287. These measurements precede bounded top-k retention for sorted DISTINCT.
Results, live cursor refusals, sparse/empty scans and unchanged backing all pass
before and after upgrade. Build inputs and full observations are retained in
`qualification/target/evidence/m2/sort-costs-build.jsonl`, `sort-costs.wasm` and
`sort-costs.log`.

A 0.26.3 comparison also exercises complete DISTINCT collection in primary-key
order. Of 511 rows, 510 meet the amount filter and collapse to two interleaved
categories. Ascending traversal returns `[0, 1]`, descending returns `[1, 0]`.
Both inspect all 511 candidates and produce 16 output bytes. Using the scanner
buffer and sorted key handles lowered pre-upgrade instructions from 7,691,064
to 7,596,835 ascending and from 7,702,690 to 7,621,134 descending. Both orders
also passed after upgrade. The measured records host shrank from 1,174,174 to
1,171,715 raw Wasm bytes (2,491 fewer code-section bytes).

This carries the cost-envelope lesson from frozen IcyDB `6d421e3`'s
`bounded_large_window_stays_within_sort_comparison_budget` regression into IC
execution measurements. It does not copy IcyDB's heap index or resource tracker:
the current bound remains 32 retained rows, and no product change is justified
by this sample. Long escaped keys, large projected payloads, maximum retained
bytes and larger populations still need separate cost evidence. Native witnesses
cover selected rich-key correctness/refusals; they are not IC performance proof.

## Matched scalar records

The scalar write comparison was retired. The measurements below describe the historical workload.

This adds one private qualification host, not a product crate. Both hosts expose
the same five query/update controls and use one three-Nat64 entity with a
`(category, id)` index. A single shared driver runs the baseline's independent
tuple oracle: 32 inserts, duplicate refusal, hit/miss reads, ordered category
listing, index-changing read/modify/replace and all-row/index checks after upgrade.
The IC DB host calls the actual product, without fault controls or the CLI's other
fixture entities. No engine code is copied into the host.

The IC DB interval includes construction of its storage runtime, compiled schema,
manifest admission, database operation and result mapping on every request.
There is no hoisted setup or benchmark-only cache. Initial database creation
runs in its init hook; installation cycles are reported separately, so its first
open call must not be presented as its entire setup cost. Subsequent writes have
no settling message. IcyDB keeps the baseline's explicit settling policy, reported
separately and included in complete write totals. Neither side uses Canic.

Both sides use the same locked Storage/Runtime/transport, Wasm release profile
and PocketIC application-subnet setup. The script records source commit, dirty
diff/status, tracked and untracked source hashes, compiler, flags, feature graphs,
build artifacts and raw measurements under `target/evidence/records-comparison/`.
Artifact inspection checks reachable query/update endpoints and records all
exports. Re-running replaces that local evidence; published numerical observations
and artifact identities remain in the [system design](../docs/design/ic-db-system-design.md#first-matched-scalar-comparison).

The first comparison passes the initial scalar ceilings, with all 32 IC DB insert
positions below their IcyDB counterparts for measured instructions and update
cycles, even before settling is included. This is an observation, not a general
speed or size guarantee. IC DB's listing uses a direct index prefix; IcyDB admits
the equivalent filter/order/limit through its fluent planner. Their richer
contracts, durable machinery and reachable internal code differ. Do not attribute
the full Wasm difference to removing SQL: SQL is disabled in the IcyDB build.
The measurement adds no product state, codec, allocator or dependency change.
The later Principal increment is measured separately in the design: it adds a
canonical identity dependency and codec branch. The scalar host grows by 410
Wasm bytes; measured operations rise by 6–10 instructions, staying below the
IcyDB comparison ceilings. This does not measure principal-heavy query workloads.

### Scalar comparison refresh (0.18)

On 2026-11-16, the then-current `make m1-records-comparison` was rerun against current IC DB and frozen
IcyDB `6d421e3`, preserving the previous complete evidence directory as
`target/evidence/records-comparison-before-018-refresh/`. The shared workload,
schemas, host sources and independent tuple oracle are unchanged: 32 inserts,
duplicate refusal, primary hit/miss, an eight-row index listing, index-changing
read/modify/replace and all row/index results after upgrade. Both engines pass.
Every IC DB insert has fewer measured instructions and complete-call cycles
than its IcyDB counterpart, even before journal settling.

The [comparison matrix](https://github.com/dragginzgame/ic-db/blob/v0.42.5/qualification/README.md#recorded-matched-measurements) carries the refreshed
headline values. Compared with the preceding scalar run:

| Observation | IC DB change | Frozen IcyDB host change |
| --- | ---: | ---: |
| Total / code bytes | +8,690 / +8,048 | +4,310 / +3,516 |
| Hit / miss instructions | +559 / +559 | -240 / -240 |
| Listing instructions | +68 | +291 |
| Immediate read/modify/replace instructions | +835 | +1,330 |
| Complete replacement cycles, including settling | +1,335 | +392 |

IC DB's lookup increase is about 0.12%, replacement about 0.10%, and listing
under 0.01%. This refresh includes accumulated product and dependency changes;
it does not isolate which change owns each byte or instruction. Retain the
current shared implementation with these measured costs; no new optimization,
cache, separate scalar path or relaxed bound was introduced for this run.
Frozen IcyDB source is unchanged; its different artifact reflects the refreshed
dependency/transport graph, not a legacy engine modification.

IC DB individual inserts span 612,576–750,489 instructions and
7,601,377–7,741,335 cycles. IcyDB spans 1,909,389–2,339,699 instructions and
8,978,031–9,410,504 cycles before settling. For replacement, IcyDB's immediate
call is 2,933,651 instructions / 10,027,899 cycles, followed by
4,090,195 / 11,170,066 settling. IC DB uses 829,457 / 7,843,732 with no settling.
Reopen uses one explicit advance for IC DB (453,236 instructions), versus two
for IcyDB (5,842,738). These are the harness's startup advances, not the entire
upgrade/install cost or a production scheduler. Stable allocation remains
1,703,936 versus 20,578,304 bytes, including supplier reservations.

Both artifacts use Rust 1.100.0/LLVM 23.1.5, the same qualification release
profile, Storage 0.74.1, Runtime 0.22.5, Types 0.20.4 and Wire 0.24.1 host
transport. The driver uses Testkit 0.106.0 with PocketIC 16.1.0. IcyDB separately
retains its product Wire 0.22.4 dependency; IC DB has none. SQL remains disabled.
The scalar IC DB host reaches direct reads/writes, not its fluent, aggregate or
maintenance engines. No current whole-product Wasm ratio follows from this run.

Evidence is under `target/evidence/records-comparison/`, including raw samples,
features, compiler, dirty diff and source hashes (`59ed763` plus captured changes).
Qualification lock SHA-256:
`a9bafdab1aeab887808d7d5f4e6e71a4bfd51540fbc3b556525981cc46dea6be`.
Artifact SHA-256:

- IC DB: `14a2dd78638a1ab3bcdf41d402e399dd6daf28dc361fac799fc086d4789b3b27`.
- IcyDB: `3e835bcad39666ead432abd9fbdfbf2c16286a9104df1277d285ee5e388683cc`.

### Matched fluent first pages (0.18)

`make m2-fluent-comparison` enables `fluent-comparison` only in the two existing
scalar hosts. They expose the same additional `fluent_listing` query endpoint,
construct typed fluent requests and return complete entity tuples through the
same transport. The original scalar controls and independent tuple oracle remain
in use. No product implementation or frozen IcyDB source changes are involved.
The ordinary scalar build keeps its five query/update exports; its regression
also passes after this shared-driver extension.

The dataset is the existing 32 three-Nat64 records with `(category, id)` index,
after replacing ID 7's category/amount with `(0, 707)`. This leaves seven rows
in category 3 and nine in category 0. Cases run on identical data before and
after an unchanged executable upgrade, after each engine's explicit startup
advances. Every returned tuple and order agrees with an independent Rust oracle;
every successful or refused query leaves stable memory unchanged.

Measured on 2026-11-16 under the scalar refresh's compiler, locked suppliers,
release profile and PocketIC setup. These are query instruction intervals,
including the existing host's open/session/admission, execution and typed result
mapping; transport encoding is outside the interval. Query cycles are not inferred.

| Fluent request over 32 rows | Rows | IC DB instructions | IcyDB instructions | Reduction |
| --- | ---: | ---: | ---: | ---: |
| Category 3, amount >= 0, ID ascending, limit 8 | 7 | 843,180 | 3,208,262 | 73.7% |
| Category 3, amount >= 200, ID ascending, limit 8 | 3 | 834,529 | 2,980,596 | 72.0% |
| Missing category 99, ID ascending, limit 8 | 0 | 558,551 | 2,052,511 | 72.8% |
| Category 3, amount >= 200, ID descending, limit 8 | 3 | 826,958 | 2,990,207 | 72.3% |
| Category >= 0, amount >= 700, category/ID ascending, limit 8 | 1 | 1,787,308 | 5,078,704 | 64.8% |
| Same indexed range, amount >= 999 | 0 | 1,786,237 | 6,287,630 | 71.6% |

IC DB's post-upgrade instruction counts are identical. IcyDB's corresponding
counts are 3,205,359 / 2,981,667 / 2,050,826 / 2,990,708 / 5,065,122 / 6,267,659.
These are settled-after-upgrade reads, not measurements of cold startup itself.
Both complete hosts include the original direct read/write controls. IC DB is
277,595 raw / 253,945 code bytes; IcyDB is 3,093,437 / 2,983,940. The increment
over their scalar-only artifacts is 44,357 / 41,982 and 6,073 / 5,566 bytes
respectively. IcyDB already reached its fluent planner in the scalar listing;
these deltas are not comparable first-use ownership costs or general entity growth.

Two contract differences are part of the result:

- IcyDB's typed `limit` caps the traversal across resumed pages; IC DB's row limit
  caps each page. This test compares only the first requested rows on fixed input,
  without claiming continuation or mutation parity.
- Legacy `PublicRead` refuses an unbounded residual scan (code 173), and the
  primary ID-range candidate also refused its index requirement (172). The final
  matched scan uses `category >= 0` with category/ID order on both sides, following
  the legacy [complete indexed-range contract](https://github.com/dragginzgame/icydb-legacy/blob/6d421e3601a3d71e42af23ea5fe6b168cb6ef2ac/docs/contracts/READ_ADMISSION.md).
  Sorting category 0 by amount descending / ID ascending is a separate capability
  probe: IC DB returns the correct top 8, top 1 and all 9 rows at limits 8/1/32;
  IcyDB consistently returns `QUERY_READ_SORT_REQUIRES_MATERIALIZATION` (174).
  The driver asserts this typed refusal before and after upgrade. It never swaps
  to trusted execution, and no speedup is computed against refused work. This
  does not mean IcyDB cannot sort through other supported lanes.

Initial refusal evidence is preserved under `fluent-comparison-unbounded-refusal/`
and `fluent-comparison-primary-range-refusal/`. The successful complete run is
under `target/evidence/fluent-comparison/`, with source diff/hashes, feature graphs,
artifacts and every observation. No SQL is enabled. Artifact SHA-256:

- IC DB: `e6e7b6944f785ddcab98494b332ddc6649a4e7488271db220c252214d01e9a3c`.
- IcyDB: `8059181d7a6da78c2f1b3c42adabf9eea44ce0bae9077431fa091cc9aea922dd`.

This closes the small first-page fluent comparison gap. Large populations,
projected results, grouping/aggregation, matched successful sorting, cursor
semantics, resource-refusal envelopes and Canic composition remain separate work.

### Matched grouped aggregates (0.19)

`make m2-aggregate-comparison` enables only `aggregate-comparison` in the existing
scalar hosts. One `grouped_aggregate` query endpoint per host executes count,
sum, minimum or maximum grouped by the required Nat64 category. Both use public
fluent APIs and the same 32-row dataset, including ID 7's replacement `(0, 707)`.
IcyDB selects the existing `(category, id)` index for category equality or
`category >= 0`. IC DB retains the default unordered primary scan because this
probe does not select an index explicitly. Both apply `amount >= minimum` as
a filter. These are equivalent results, not matched physical access paths.
No SQL, trusted fallback or client reducer is used.

Eight selections cover one category, sparse matches, a missing category, all four
groups and empty results. All 32 cases agree with an independent tuple/arithmetic
oracle before and after upgrade, and every query preserves the raw stable backing.
There are no null operands in this fixture. Empty input yields no groups. The
normal scalar host's export set stays unchanged; the shared driver's scalar and
fluent regressions also pass using preserved artifacts.

On release `v0.26.1` (`d9ab915`), all 32 cases again matched the oracle
before and after upgrade. Settled instruction counts for all 32 rows across
four groups were:

| Terminal | IC DB 0.26.1 | Frozen IcyDB |
| --- | ---: | ---: |
| Count | 3,238,991 | 3,663,117 |
| Sum | 999,823 | 3,915,746 |
| Minimum | 1,020,127 | 3,785,659 |
| Maximum | 1,035,990 | 3,790,824 |

Grouped count also used 3,238,992 instructions after upgrade. The benchmark's
all-category filter is `category >= 0` on a required Nat64. The 0.26.1
count planner selected the category index and visited every owner. The local
planner change keeps a primary scan for this full-domain comparison. The same
settled grouped count takes 989,156 instructions (69.5% fewer than 0.26.1).
With residual amount thresholds of 700 and 999, it takes 918,186 and 911,365.
All five category-equality cases remain within 0.3% of their 0.26.1 costs.
The aggregate benchmark Wasm grew by 120 raw bytes (104 code-section bytes).
These measurements use the same 32-row population and do not establish a
selectivity threshold for larger datasets.

Selecting a complete unique key for synchronous sums and extrema adds 370
bytes to the same benchmark Wasm relative to the full-domain fix. None of its
24 sum/min/max selections supplies a complete unique key. Settled instructions
rose by less than 0.07% across those controls. A separate native query witness
uses a present-only unique index and a one-candidate budget. A hit fetches one
owner, a miss fetches none, and a residual mismatch discards the fetched row.

On the same 32-row fixture, reusing the scanner's comparison buffer and
overwriting equal-sized winners reduced four-group minimum from 1,020,382 to
1,010,995 instructions and maximum from 1,036,245 to 1,017,278. Single-match
extrema cost about 0.02% more. The benchmark Wasm grew by 159 raw bytes
(115 code-section bytes) relative to the unique-lookup build above. All 32
comparison cases passed before and after upgrade.

Releasing comparison keys at finalization and using a stable sort for aggregate
order reduced the four-group count/sum/min/max queries by 522–734 instructions
relative to the extrema-buffer build. The aggregate benchmark Wasm shrank by
25 raw bytes (23 code-section bytes). In the separate installed job envelope,
32 groups with tied counts produced 25 qualifying groups. Its first successful
three-row page took 1,281,492 instructions versus 1,313,935, and replay after
upgrade preserved the same page. The measured calls include job handling.

The next finalization pass filters each checked group before buffering it.
Compared with the preceding recorded build, the same aggregate benchmark Wasm
fell from 349,254 to 348,798 raw bytes (455 fewer code-section bytes).
The four full-input grouped queries used 2,089–2,302 fewer instructions;
the largest increase among all 32 selections was 32 instructions.
On the separate 32-group job witness, the first successful filtered three-row
page took 1,258,211 instructions, down from 1,281,492.

Iterating the admitted projection mask in field order reduced the four-group
count and sum by another 3,405 instructions each, and minimum and maximum by
3,981 each. Of the 32 settled cases, 20 improved and 12 cost three additional
instructions each. The aggregate benchmark grew by 103 raw Wasm bytes (66 code
bytes). The 32-group job's first successful page took 1,257,971 instructions.
These figures compare directly with the finalization pass above.

Borrowing the scanner's key buffer to find existing groups reduced the same
four-group count and sum by a further 11,485 instructions each, and both extrema
by 11,398. Twenty settled selections improved; the other twelve added 12
instructions each. The benchmark Wasm grew from 348,901 to 349,345 raw bytes
(442 additional code-section bytes). The native state-bound witness now uses
24 text groups: all 24 fit with a Nat64 sum result, while the larger completed
U256 results exceed 128 KiB even when the output filter rejects every group.

A discarded experiment also selected non-unique equality prefixes for synchronous
value aggregates. On this population, the missing-category sum fell from
884,516 to 537,049 instructions, but the seven-match sum rose from 911,260
to 1,169,214. Fewer candidates can still cost more when every secondary entry
requires a separate owner read. This experiment leaves the shipped planner intact.

Measured 2026-11-16. Query instruction intervals include open/session creation,
admission, execution and output mapping, excluding transport encode/decode.
Query cycles are not inferred. Four-group output is count `(9, 8, 8, 7)`, sum
`(2147, 1200, 1280, 1290)`, min `(40, 10, 20, 30)` and max `(707, 290, 300, 310)`
in category order 0–3.

| Selection / terminal | IC DB instructions | IcyDB instructions | Reduction |
| --- | ---: | ---: | ---: |
| All rows, grouped count | 926,034 | 3,657,854 | 74.7% |
| All rows, grouped sum | 939,805 | 3,914,882 | 76.0% |
| All rows, grouped minimum | 967,024 | 3,784,791 | 74.4% |
| All rows, grouped maximum | 984,100 | 3,789,956 | 74.0% |
| Category 3, amount >= 200, count | 830,800 | 2,491,948 | 66.7% |
| Category 3, amount >= 200, sum | 834,059 | 2,546,204 | 67.2% |
| All categories, amount >= 700, sum | 851,682 | 3,565,598 | 76.1% |
| All categories, amount >= 999, sum (empty) | 843,328 | 3,540,281 | 76.2% |

Across all 32 settled cases the instruction reduction is 55.7–76.2%. IC DB's
post-upgrade counts are identical; legacy four-group counts are 3,657,651 /
3,912,529 / 3,782,438 / 3,787,603. These are settled reads after startup, not cold
startup measurements. Aggregate-enabled hosts are 296,900 raw / 272,519 code
bytes versus 3,262,572 / 3,151,697: 90.9% smaller raw Wasm for this reachable
workload, not a whole-product comparison. Added bytes relative to the recorded
scalar artifacts are 63,662 / 60,556 versus 175,208 / 173,323; shared reachability
and different result representations prevent interpreting these as per-query costs.

IcyDB returns Decimal for integer sums. Its host converts only exact, in-range
integers to the common tuple; IC DB uses a declared Nat64 result record. Small
fixture totals fit both contracts. This does not compare overflow, rounding,
optional inputs, rich keys, averages, DISTINCT, retained jobs or contention.
Legacy requests allow four groups / 64 KiB state, within its public cap; IC DB
retains its standard 32-group / 128 KiB bounds. Actual output has at most four
small groups; this is not a matched maximum-state or memory comparison.

The first candidate requested 128 KiB from legacy and correctly refused with
code 176. After correcting that harness limit, plain zero-key field aggregates
refused with code 3. Frozen
[zero-key regressions](https://github.com/dragginzgame/icydb-legacy/blob/6d421e3601a3d71e42af23ea5fe6b168cb6ef2ac/crates/icydb-core/src/db/session/tests/cardinality_tiebreak/zero_key_aggregates.rs)
document that route's special DISTINCT/expression policy. Both final hosts use
explicit category groups instead. Neither refusal is counted as a speed result;
this is not a claim that legacy lacks scalar aggregates through other lanes.
Its metadata-only exact count is also outside this workload. No frozen code was
copied or changed; the retained lesson is to establish admitted shape, complete
input and empty-result semantics before comparing reducer costs.

Evidence: `target/evidence/aggregate-comparison/`, source `88dca75` plus captured
working diff, Rust 1.100.0 / LLVM 23.1.5, locked release-profile Wasm builds and
PocketIC 16.1.0. SQL is disabled in both feature graphs. Qualification lock SHA-256:
`74eb27791daf83bf5ee173d770290c323ed961bc4d809565f27df7417ddfa16d`.
Artifact SHA-256:

- IC DB: `481d59fed658cd5fd9413b77e39ec6fd15605af0efd8f031e00326bdf63d8e69`.
- IcyDB: `8afaafec05a234b8d63292515df04088526bf5484ae775a233889a5478858c57`.

Earlier attempts remain in `aggregate-comparison-initial/` and
`aggregate-comparison-zero-key-refusal/`. No product code, durable state, new
workspace package or dependency is added. Broader grouped and retained-job
comparisons remain open.

### Application workload and Wasm growth on Storage 0.78

The application run uses the 0.22.3 product (`4dccadc`) and its locked Storage
0.78.0 on PocketIC. One database contains parents with unique codes, items
indexed by parent and score, and links to items. An independent map model checks
153 attempted batches and 612 snapshots across six upgrades. The sparse
listing runs while an exact aggregate is in progress. With a one-candidate
budget, its four calls return zero, zero, one and zero rows. The first two
empty pages carry continuations. The fourth establishes exhaustion. The calls
take 468,992, 452,268, 480,160 and 381,621 instructions including opening.

An unrelated write, a refused write, a no-op and an upgrade preserve aggregate
progress. A committed input change invalidates it. A fresh run completes with
12 and retains that answer across another insert. Later upgrades interrupt copy
and validation of these same records. Reads through the published target agree
with the transformed model, including during retired-source cleanup.
Three-entity inserts cost 2.01–2.30M instructions and 9.05–9.34M cycles.
The 13 source read-modify-write samples cost 1.49–1.97M instructions and
8.51–15.38M cycles. This is a small deterministic application history.
A matched legacy lifecycle run and production contention remain open.

**Controlled growth.** Each installed variant checks its reachable operations
against independent expected rows, including after upgrade. The direct builds
use point, primary page and secondary prefix operations. The fluent builds
execute eight query shapes per entity through the same endpoint. Numbers below
are changes in uncompressed bytes at the release build profile.

| Single change | Added Wasm bytes | Added code bytes |
| --- | ---: | ---: |
| Direct entities, 1 to 8, retained host | 17,696 | 17,353 |
| Direct entities, 8 to 32, retained host | 64,162 | 62,999 |
| Fluent entities, 1 to 8, eight shapes each | 28,103 | 27,688 |
| One entity, add a second two-field index | 157 | 109 |
| One entity, make the first fluent query reachable | 40,133 | 38,047 |
| One entity, expand from one to eight fluent shapes | 1,309 | 1,281 |
| Add eight application mapping call sites | 1,791 | 1,791 |

The fluent slope is 4,015 raw bytes per added entity. Direct operations alone
add 2,528 per entity from one to eight and 2,673 from eight to 32. The 2 KB
objective remains open. Most of the first fluent query's cost is shared across
subsequent shapes. Multiplying typed entities still matters even at fixed shape
count. The seven-entity differential includes 10,407 extra bytes when fluent
operations are reachable. These differences measure reachability and do not
identify individual functions.

**Where the repeated code lives.** Symbol-bearing builds of all four
direct/fluent, one/eight-entity variants match their respective measured Wasm
byte for byte across all non-custom sections. In the eight-entity fluent build,
there is one 20,008-byte `fetch_rows` body and one named entity-page decoder.
There are eight 202-byte typed `fetch` wrappers and eight 128-byte typed
`revision` wrappers. Within each family only two bytes of the embedded schema
address differ. Seven additional copies of both families occupy 2,310 function-body
bytes in that artifact. This measures repetition within the eight-entity build.
Inlining and layout change between builds, so it is not a removable-byte forecast.

At fixed eight entities, enabling the eight fluent shapes grows the fixture's
dispatch body from 19,491 to 28,022 bytes. Dispatch includes request construction,
typed calls and inlined library work. The earlier [schema-pointer experiment](#deeper-specialization-investigation-018)
merged the fetch wrappers at a measured execution cost. Keep the typed boundary
and shared executor. The current audit changed no engine code. Names, per-function
sizes and the section comparison are in the application receipt's `attribution/` directory.

The extra index adds little Wasm but increases read-plus-replace work from
1,210,588 to 1,719,521 instructions excluding opening. Both index values change.
The full two-call balance cost increases from 15,533,354 to 16,080,971 cycles.
For the first fluent shape at eight entities, the four opening stages sum to
173,740 instructions warm and 535,288 after upgrade. Execution itself uses
230,727 and 232,015 respectively. Cold schema construction and ordinary
execution are separate costs in the retained-host fixture.

**Canic endpoint composition.** Four release Wasm builds use the committed Canic
0.220.0 database witness at `d652c55`, pointing its DB and Storage dependencies
at IC DB 0.22.3 and Storage 0.78.0 in an isolated source copy. Schema, protocol
types, owner guard and build profile are fixed. The table counts application
endpoints in addition to the common init export.

| Reachable application endpoints | Wasm bytes | Code-section bytes |
| --- | ---: | ---: |
| One listing | 481,002 | 369,977 |
| Eight listings sharing the handler, each with its own frame ID | 492,544 | 375,063 |
| Listing and write | 591,700 | 454,770 |
| Listing, write and inspection | 715,588 | 539,112 |

The seven additional listing exports added 11,542 bytes total, including 5,086
code bytes. The write handler added 110,698 bytes over listing alone. Inspection
added another 123,888 bytes. Those last two increments include the newly reachable
operations and their transport types. The eight-listing build is an experimental
channel-count control made by repeating Canic's query mount with distinct export
names and method IDs 9001–9007. The released adapter supplies the three standard
endpoints. Export names and Wasm validity were checked for each build. Endpoint
latency, cycles and a matched legacy host remain unmeasured in this experiment.

To repeat the application, entity and query checks with their recorded lockfile,
use the qualification changes against `v0.22.3` and a prepared PocketIC server.

```sh
make m4-lifecycle
make m1-entity-growth
make m2-query-growth
```

Local receipts are in `target/evidence/application-growth-0223/` and
`target/evidence/canic-growth-0223/`. They retain the build inputs, Wasm and
logs. The Canic receipt includes its pinned source copy and variant build script.
The earlier growth and mixed-history receipts are preserved under their
`-before-0223` names.

### Storage 0.78 count comparison

The count workload ran on IC DB 0.22.2 (`97e49f2`) with Storage 0.78.0 and frozen IcyDB `6d421e3` on PocketIC. Both returned the expected counts at 32, 128, 256 and 512 rows and across upgrades. The table shows query instructions after writes settled at 512 rows.

| Count | Result | IC DB | Frozen IcyDB |
| --- | ---: | ---: | ---: |
| Whole entity | 512 | 625,558 | 1,417,729 |
| Category 0 | 129 | 15,930,527 | 1,507,177 |
| Category 3 | 127 | 16,639,262 | 1,499,808 |
| Missing category | 0 | 826,300 | 1,515,365 |

IC DB reads maintained metadata for the whole-entity count. For a category it traverses an index and checks the matching rows. IcyDB maintains category counts during writes. A separate IC DB profile on category 0 measured 531,547 instructions to open the database and 15,466,901 to execute the count. Traversing the raw index cost 1,546,322 instructions. Adding owner-row fetches to that control raised it to 13,356,926. Fetching matching rows accounts for the largest measured increment.

The explicit fluent `count_index_entries()` terminal subsequently ran in the same count-profile canister as the validated count. With 129 matches at 512 rows, execution took 1,226,592 instructions versus 15,467,227. Opening added 531,555 to each, giving 1,758,147 versus 15,998,782 overall. Both returned 129 before and after upgrade. The native corruption witness counts a deliberately dangling entry and verifies `count_validated()` refuses it. Reproduce using `IC_DB_COUNT_EVIDENCE_DIR="$PWD/qualification/target/evidence/index-entry-count-078" make m2-count-profile` (modes 5 and 1).

The historical matched Wasm artifacts were 310,716 bytes (285,487 code) for IC DB and 3,115,697 bytes (3,006,452 code) for IcyDB. The two evidence directories contained the source revision and diff, lockfile, Wasm, hashes and `results.log`. The original checkout used these commands:

```sh
IC_DB_COUNT_EVIDENCE_DIR="$PWD/qualification/target/evidence/count-storage-078" make m2-count-comparison
IC_DB_COUNT_EVIDENCE_DIR="$PWD/qualification/target/evidence/count-profile-storage-078" make m2-count-profile
```

### Exact count scaling (0.19)

The original `make m2-count-comparison` selected a separate `count-comparison` feature in the
same scalar hosts. It compares equivalent whole-entity and category-equality
counts using IC DB `query.work_limit(512).count()` and frozen IcyDB
`execute_exact_count()`. IC DB explicitly selects `category,id` for category
counts; the legacy terminal reads maintained cardinality metadata and refuses
unavailable metadata instead of falling back to a scan. No grouped aggregate,
SQL or client reduction substitutes for either terminal.

The existing 32-row workload first rejects a duplicate insert and moves ID 7
from category 3 to 0. The driver then grows the population to 128, 256 and 512
using individual inserts, explicitly settling each legacy write. Counts cover
the whole entity, categories 0/3 and missing category 99; an independent source
vector supplies expected cardinalities. Upgrade checks repeat at 32 and 512
rows. All 24 requests per engine return the expected count or explicit work
refusal and preserve backing. Sampled rows survive the final upgrade. This
qualifies settled counts, not reads during legacy recovery or metadata rebuild.

Measured 2026-11-16; intervals include host opening/session construction,
admission, execution and result conversion, excluding transport. These are
instructions, not inferred query cycles or isolated metadata-lookup costs.

| Population / count request | IC DB instructions | IcyDB instructions | Result |
| --- | ---: | ---: | --- |
| 32, whole entity | 771,727 | 1,193,000 | Both 32 |
| 32, category 0 | 886,654 | 1,281,586 | Both 9 |
| 128, whole entity | 1,564,302 | 1,265,471 | Both 128 |
| 128, category 0 | 2,176,558 | 1,355,299 | Both 33 |
| 256, whole entity | 2,690,976 | 1,295,035 | Both 256 |
| 256, category 0 | 4,014,959 | 1,387,102 | Both 65 |
| 512, whole entity | 4,856,372 (refused) | 1,413,832 | IC DB `Limit`; legacy 512 |
| 512, category 0 | 7,795,044 | 1,503,444 | Both 129 |
| 512, category 3 | 7,328,021 | 1,496,075 | Both 127 |
| 512, missing category | 746,763 | 1,511,632 | Both zero |

IC DB's populated counts grow with scanned rows; legacy's complete-call cost
still grows somewhat despite avoiding row enumeration. This fixture's crossover
is between 32 and 128 rows for populated selections, not a universal threshold.
An empty explicit prefix remains cheaper in IC DB. At 512 whole-entity rows,
IC DB cannot observe exhaustion inside its 512-candidate budget and refuses;
subsequent prefix counts still succeed. It never returns a prefix total.
Post-upgrade IC DB counts are identical; legacy's 512-row whole/category-0/category-3/
missing counts use 1,415,167 / 1,503,188 / 1,495,819 / 1,511,376 instructions.
IC DB retained count is available but its cost is not measured here.

The initial candidate omitted `using_index`; IC DB's default unordered primary
scan also exhausted work for category counts at 512 rows. Evidence remains in
`count-comparison-primary-scan/`. The successful probe explicitly selects the
index for those queries. The preceding grouped receipt is corrected to record
its actual primary-scan/index distinction without changing historical numbers.

This demonstrates useful legacy functionality, not a mandate to port its
cardinality subsystem. Frozen
[exact-count admission](https://github.com/dragginzgame/icydb-legacy/blob/6d421e3601a3d71e42af23ea5fe6b168cb6ef2ac/crates/icydb-core/src/db/session/query/exact_count.rs)
and [prefix-cardinality regressions](https://github.com/dragginzgame/icydb-legacy/blob/6d421e3601a3d71e42af23ea5fe6b168cb6ef2ac/crates/icydb-core/src/db/index/cardinality/tests.rs)
require complete, synchronized metadata and refuse partial projections after
capacity loss. Historical cardinality-build progress also had to survive journal
folds. IC DB had no such counts in this run; introducing them adds write and durable
identity obligations. No product/frozen code, durable metadata or
ordinary-write responsibility changes in this probe. Counter maintenance overhead
and larger/other index distributions remain unmeasured.

Evidence: `target/evidence/count-comparison-before-maintained-count/`, source `88dca75` plus captured
working diff, Rust 1.100.0 / LLVM 23.1.5, locked release Wasm and PocketIC 16.1.0;
SQL disabled. Qualification lock SHA-256:
`74eb27791daf83bf5ee173d770290c323ed961bc4d809565f27df7417ddfa16d`.
IC DB is 278,637 raw / 254,734 code bytes; legacy 3,111,171 / 3,002,089.
These are the scalar controls plus one count endpoint, not whole-product sizes.
Artifact SHA-256:

- IC DB: `2e69499ddec2203f5e45ab28ed1e4ec24996b9677f99b17b5478990ac0ec1ddf`.
- IcyDB: `8ba4b59598ec565f9ad2395ef2771050d270f9b28b2b63a01ecdae881b022a35`.

### Count cost decomposition (0.19)

`make m2-count-profile` builds only the IC DB host with `count-profile`, which
includes the original count endpoint and one read-only diagnostic endpoint.
The ordinary comparison and CLI do not expose it. The same driver grows the
fixture through 32/128/256/512 rows and checks counts, refusal, unchanged backing
and upgrades. The original matched-count artifacts remain separate and unchanged.

Two modes execute real product counts (primary scan or explicit category index)
with instruction timestamps around database opening and query execution. Three
controls read the supplier map directly: primary rows; index entries and owner
bytes; and index entries plus owner-row fetches. Raw controls use fixed physical
prefixes for this Nat64 fixture, omit integrity/admission/reducer work, and are
not supported database queries. They read actual payloads, validate expected
counts independently and cap traversal at the 512-row fixture envelope. Passing
them does not authorize skipping product integrity checks.

Measured 2026-11-16, after settled writes:

| Population / category-0 matches | Product opening | Raw index traversal | Raw index plus row fetches | Validated indexed count work |
| --- | ---: | ---: | ---: | ---: |
| 256 / 65 | 458,557 | 582,060 | 2,655,531 | 3,577,438 |
| 512 / 129 | 461,341 | 1,083,725 | 5,580,445 | 7,377,587 |

Work columns exclude opening; raw-map opening is 394,324 instructions. At 512
rows the incremental owner-fetch control accounts for about 4.50M instructions,
while the difference between that control and the full engine is about 1.80M.
These are controlled comparisons, not exact additive profiling samples: raw keys
use `Vec<u8>` rather than the product's bounded key wrapper, and the controls
omit admission and validation. Nevertheless, fetching scattered owner rows is
the largest observed indexed-count increment; opening is only about 6% of the
full indexed call. Caching opening cannot remove its population-dependent work.

At 256 rows the validated primary scan with category filtering costs 2,490,126
work instructions versus the indexed count's 3,577,438, despite examining all
256 rather than 65 candidates. Whole-entity validated scanning costs 2,236,393
versus 1,533,773 for raw primary traversal. At 512 rows the primary count refuses
at its work boundary after 4,404,913 work instructions; raw traversal completes
at 3,021,394. Raising the bound only moves that boundary. These supplier-version
observations do not justify changing storage structure around its current tree
implementation or adding a statistical planner.

The query path loads the owner row, validates its complete encoding and primary
key, reconstructs row/index consistency, evaluates predicates and then counts.
That invariant also detects missing owners and stale/wrong entries. Index-only
counting would reduce work but would change that guarantee. Durable cardinality
would avoid enumeration, with different obligations: atomic counter deltas,
missing/corrupt metadata refusal, rollback, initialization and supported format
migration. The current same-schema transition refusal means an internal-format
upgrade must be admitted deliberately, not smuggled in as ordinary reopen.

The resulting experiment is one maintained whole-entity count per entity, using
the existing bounded preparation/commit boundary, and an explicit metadata-count
contract distinct from row-validating `count`; its findings follow below.
The subsequent hard-cut decision waives an old-format converter. Indexed-prefix counts are a separate
extension because their number and write fan-out depend on distinct prefixes.
Do not copy legacy's online cardinality build, journal folding, broad statistics
or fallback framework. Retain its lesson that unavailable/partial metadata must
never masquerade as an exact count. No product counter or integrity behavior is
changed by this investigation; retained counts remain available for larger scans.

Evidence: `target/evidence/count-profile/`, source `88dca75` plus captured diff,
Rust 1.100.0 / LLVM 23.1.5, PocketIC 16.1.0, the same locked supplier graph as the
matched count run. The instrumented host is 283,837 raw / 259,418 code bytes,
SHA-256 `a6afbab9fafd0001024f664f4acde551e58ef85315c5d67be39a5705cb355483`.
Its extra reachable measurement code shifts instruction costs slightly, so its
numbers are not replacements for the original matched-count receipt. Every
profile case passes before/after upgrade with stable backing unchanged.

### Maintained entity-count candidate (0.19)

Investigated 2026-11-16 in a disposable source copy, with no product source or
shipped format change. The candidate extends the existing per-entity revision
record from 8 to 16 bytes: revision plus exact row count. Preparation accumulates
the final insert/delete delta per entity, checks arithmetic, and publishes count,
revision, rows and indexes in the existing synchronous rollback boundary. Replaces
leave the count unchanged; no-op writes leave the entire backing unchanged.
This adds eight logical payload bytes per entity, no additional metadata key or
per-batch metadata lookup/write, and no journal or cardinality-build lifecycle.

The experimental `cardinality::<E>()` reads admitted metadata without inspecting
rows. It is not a transparent replacement for the row-validating fluent `count`.
Missing or malformed metadata refuses; arbitrary well-formed count corruption
cannot be detected by a metadata-only read. The benchmark substitutes this call
only for whole-entity counts; category counts retain ordinary indexed execution.

| Whole-entity population | Current IC DB scan, instructions | Candidate metadata, instructions | Frozen IcyDB metadata, instructions |
| --- | ---: | ---: | ---: |
| 32 | 771,727 | 475,919 | 1,193,000 |
| 128 | 1,564,302 | 483,637 | 1,265,471 |
| 256 | 2,690,976 | 489,214 | 1,295,035 |
| 512 | Refuses after 4,856,372 | 574,791 | 1,413,832 |

The candidate completes all expected counts and preserves them across executable
upgrade. It uses 59.3% fewer instructions than legacy at 512 rows, including
database opening and the public call's work. One metadata lookup still has tree
and opening costs; this is not a promise of constant instructions at every size.
The scan refusal is not a successful performance comparator. Prefix counting is
not solved: category 0 at 512 rows costs 7,824,202 instructions, versus the
unchanged engine's 7,795,044 and legacy's 1,503,444.

Against the original IC DB count artifact, the 32 sampled inserts each add 1,146
instructions/cycles; the complete read/modify/replace adds 1,638 (830,081 to
831,719 instructions, about 0.20%; cycles 7,844,600 to 7,846,238). Rejected insert
adds 172 instructions/cycles; a primary hit adds 44 instructions. These small
regressions belong in the tradeoff, not a claim of free counts. The host grows
from 278,637 to 279,796 uncompressed Wasm bytes (+1,159), and from 254,734 to
255,796 code bytes (+1,062). Both end at 1,703,936 allocated stable-memory bytes;
allocation granularity hides the extra metadata payload. High fan-out and
multi-entity Wasm write costs remain unmeasured for this candidate.

Four native tests cover empty/multiple entities, final net-zero deltas, replacement,
no-op preservation, late batch refusal, missing/malformed metadata, checked
overflow/underflow, reopen, interrupted same-format copy, and refusal to publish
when source/target counts differ. Target counts are rebuilt through private copy
inserts. This uses the existing key-preserving, whole-database copy contract; it
does not support transformations that add or remove records.

A separate fault-enabled Wasm artifact proves successful insert/delete/replace
and net-zero batches, no-op and late-refusal backing preservation, and full
message rollback after a successful database commit. It also proves same-format
upgrade and bidirectional old/new format refusal with backing unchanged and
service restored by reinstalling the matching executable. The measurement host
has no fault endpoint. These checks do not replace supplier-write-boundary trap
coverage or qualify the entire maintenance lifecycle for the candidate.

**Historical candidate limitation:** this prototype used a distinct manifest and
canonical contract version. It safely refused old data but could not convert it.
The maintainer subsequently authorized a hard cut without a converter. The
adopted form below versions all physical manifests, retaining schema fingerprints.
Ordinary open must not synthesize missing metadata.
Prefix counts remain a separate bounded fan-out/storage proposal. Legacy's
fail-closed exact-cardinality behavior is the lesson retained from
`executor/aggregate/exact_terminal` at `6d421e3`; its generation, online build,
journal folding and publication framework are not copied. The prototype is
independently implemented within IC DB's existing batch/copy boundaries.

Receipt: `target/evidence/entity-count-candidate/`, based on `88dca75` plus
captured pending qualification changes and `candidate.patch`. The final patch
SHA-256 is `e9d594ca658687f12647fff7d906c2bfae8b208e294e00dc05ecc893bee136ae`.
Compiler, locks and PocketIC match the count comparison. Measurement artifact:
`802dfcadd39f1e394e5e5d1c531205a73c83cd58c7057d70349a891b23488526`;
separate proof artifact:
`12843ca741f5e05fcd80f621ecaba791fea0fc5053536e1fd0fa061365f3e541`.
Native invariants, PocketIC count workload and rollback/format proof pass;
focused Clippy covers the candidate library/test, Wasm host and proof driver.
The durable outcome of this disposable experiment is this contract/cost finding,
not a second maintained engine or a new product API.

### Maintained-count adoption (0.19)

The maintainer authorized a hard cut after the experiment: no old-format
conversion or backfill is required. `Database::cardinality::<E>()` now reads the
16-byte revision/count record under live format `ICDBMF02`. Frozen maintenance
and copy/retired records also version to `ICDBMT02`/`ICDBCP02`, preventing old
in-progress work from resuming under the new layout. Old records refuse intact;
there is no reset path. Schema fingerprints and row/index encoding are unchanged.
This replaces the prototype's schema-grammar bump with the existing physical
format admission boundary.

One named entity-state record owns encoding, count and revision. Writes compute
final net deltas during preparation and publish both values in the same existing
metadata write. Missing/malformed metadata, count overflow and underflow refuse
before mutation. Metadata-only counts do not inspect row/index integrity; fluent
`count()` retains its existing semantics. No prefix counters, journals, background
builders, new package or dependency are introduced.

`make m2-count-comparison` now uses `cardinality` for whole-entity requests and
the ordinary explicit index for category counts. `make m2-count-profile` still
profiles real scanning modes independently. The preserved scan receipt above
must not be relabelled as a metadata result.

Native `cardinality`, `schema_reuse`, `maintenance`, `schema_copy` and `records`
tests cover deltas, refusal, corruption-contract separation, physical format
rejection, copy/cancellation/publication and retained metadata admission. The
focused retained-job invalidation test keeps revision behavior explicit. The
existing Wasm commit-failure host exposes count observations only under its fault
feature; its driver checks counts alongside revision and backing restoration at
every injected write trap, real instruction exhaustion, growth refusal/retry and
upgrade. Ordinary hosts do not acquire these fault controls.

Final adopted measurement, 2026-11-16: the whole-entity count costs 574,791
instructions at 512 rows, unchanged from the prototype. Category-0 counting still
costs 7,795,079 versus legacy's 1,503,444. The final host is 279,604 raw / 255,700
code bytes: +967 / +966 over the original scanned-count host. Each of the 32
sampled inserts adds 649 instructions/cycles; read/modify/replace adds 940
(831,021 instructions, 7,845,540 cycles), about 0.11% instructions. Duplicate
refusal adds 30 instructions/cycles and primary-hit instructions are unchanged.
Allocated stable memory remains 1,703,936 bytes. These measurements include the
same reachable scalar/query controls; they do not establish general write costs.

The matched count workload passes for both engines. Supplier fault qualification
passes all 137 replacement backing-write traps, actual instruction exhaustion,
growth refusal at the batch beginning at ID 1700, successful retry, and unchanged
reopen. Six Wasm copy tests pass cancellation, publication, managed values,
successive migrations, intervening writes and retired cleanup under the new
formats. Native revision-invalidation behavior remains unchanged.

Evidence: `target/evidence/count-comparison/` for final performance and captured
source/locks; `target/evidence/entity-count-adoption/` for focused qualification.
IC DB artifact SHA-256:
`9f91fab79dbf0d2ff590dcf1dc6ffe4cefcfdb2b826ae167aee86bb574bcb475`.
The earlier scan and candidate artifacts retain their separate identities above.
No frozen IcyDB code, metadata or release was changed.

### Canic typed application integration (0.19)

Canic now owns the optional adapter and `qualification/canic-db-witness`.
Its focused `make db-test` qualifies a real application in local PocketIC,
building normal and fault-enabled Wasm through the current Canic workspace.
The witness consumes IC DB Git revision
`a8b2b8406e8388619e0836ad9785939209cd13e1`; it does not use the prefix-count
candidate. The adapter was first qualified against isolated Canic revision
`e84702b3bdcf4eb209476aadd053df21f18dd8eb`, then moved into Canic and requalified
with its existing Wire 0.24.2 selection. Unrelated pending Auth work is preserved.
Canic's adapter changes are local and uncommitted; no release or push is claimed.

```sh
make -C ../canic db-test
```

Prepare Canic's simulator with its `make qualification-setup`, or explicitly
select an already prepared directory through `IC_TESTKIT_SERVER_DIRECTORY`.
The adoption run used IC DB's prepared `.tools/m0-pocketic` directory. No
deployment, initialization of a live database or simulator download is implicit.
The temporary IC DB adapter patch and runner are removed; do not maintain a second
adapter or fixture protocol here.

The candidate mounts `db_inspect`, `db_query` and `db_write`. Their passive types
and Wire identities belong to the application. Canic captures the actual caller,
invokes synchronous application authorization before payload copying/decoding,
then delegates framed transport to Wire and execution to Platform. The application
explicitly initializes its owner allocation and IC DB allocation, declares `Item`
with named `id`/`score` fields and a `score,id` index, and constructs existing fluent
operations. No engine dependency, endpoint registry, schema compiler, authorization
store, migration controller or dynamic query executor is added to the adapter.

The installed test passes these externally observable checks:

| Boundary | Observed result |
| --- | --- |
| Inspection | Actual declared entity, field types and index names; current admitted row count |
| Authorization and framing | Wrong caller denied before malformed payload decoding; wrong method/direction and oversized frames refuse; rejected writes leave the database empty |
| Batch interactions | A conflict with an existing key and duplicate targets refuse the complete batch |
| Sparse listing | Two nonmatches produce an empty page with progress; continuation returns the expected later rows; completion is explicit |
| Continuation admission | Changed predicate and malformed cursor refuse; work outside the application's bound refuses |
| Upgrade | Five upgrades preserve stored owner/data; unchanged query continuation works after the first upgrade |
| Reply failure | An oversized application reply traps after successful mutation; row count remains unchanged and the same inserts succeed on retry |
| Maintenance | Reads/writes refuse while frozen, including after reinstalling the ordinary source executable; explicit supported cancellation restores access |
| Fault isolation | Ordinary Wasm has no private fault/maintenance endpoint |

Requests permit 1–3 results and 1–4 examined candidates; writes contain at most
four rows. Engine output is bounded to 1 KiB and transport to 64 KiB. These are
witness envelopes, not new product limits. Authorization is deliberately one
installation-owned principal; tenant/row policy, multi-application composition,
schema graph growth, complete migration workflows and a deployed application CLI
are not established by this test. The normal `db` CLI still uses its local fixture.
No performance comparison with legacy Canic/IcyDB is claimed.

Canic's current `target/db/` contains the source archive, lockfile/compiler/features, Cargo
artifact messages, normal/fault Wasm and passing installed run log. Historical
isolated evidence remains under IC DB's
`qualification/target/evidence/canic-db-integration/`, including the original
patch and source snapshot. Historical artifact SHA-256 (not the adoption build):

- Normal: `5083e0f1c5018ffa6cb78e9e228de3c2ace1978563390f1e96d705ae1375f525`.
- Fault: `dd39dc5e850085286f8ef811a58c3107e66a7c5e6dcd82f6c23d4c9bcc138924`.

Ownership review: IC DB retains its existing executor, codecs, schemas and durable
format. Canic's established Blob mounting pattern supplies the adapter mechanics;
IcyDB's frozen `guards/mod.rs` supplies the retained authorization-before-request
lesson, not copied SQL or session machinery. The witness's owner record is
application state, not a new database representation. Canic is now the sole
source/test owner. The application-specific request types do not establish a
generic remote CLI contract. Canic handles remote inspection.

### Maintained prefix-count candidate (0.19)

Rerun on Storage 0.78.0 with the 0.22.2 engine: at 512 rows the control's validated count of category 0 (129 matches) took 15,930,527 instructions. The candidate's explicit metadata lookup took 803,157. Mean insert cost across the first 32 inserts rose from 934,343 to 1,118,875 instructions. The read-modify-write that moved one row between categories rose from 1,219,344 to 1,695,795. Replacing a row within its category took 1,214,436 and 1,216,687 respectively. Reachable Wasm grew by 6,928 bytes, including 5,777 code bytes. The control and candidate use separate Wasm builds. Ordinary fluent counts in both builds still check each owner's row.

The Storage 0.78 receipt was captured on v0.22.2 with its recorded working diff. The [v0.22.3 runner](https://github.com/dragginzgame/ic-db/blob/v0.22.3/scripts/measure-prefix-counts.sh) and its patch reproduce the native candidate from a clean checkout. Run `make m2-prefix-candidate` at that tag for the historical comparison. The candidate passed its native and count journeys. Its fault sweep hit the probe’s maximum write count before one replacement completed, so this run does not qualify candidate rollback at every write. Product index-entry counting uses no maintained prefix records. The receipt contains `native.log`, `control.log`, `candidate.log`, the exact applied patch, and source and artifact identities.

Parked by maintainer sequencing: application integration and engine maturity take
priority over further optimization. Retain this evidence without adopting the
candidate format or its additional durable counter obligations.

`make m2-prefix-candidate` at that tag copies its source to an ignored evidence
directory and applies the reviewed [candidate patch](https://github.com/dragginzgame/ic-db/blob/v0.22.3/qualification/experiments/prefix-counts.patch)
only there. It builds the tagged control, the candidate and frozen IcyDB, then runs
native invariants, matched count/write journeys and real IC rollback checks.
The existing engine under `crates/`, its format and public API remain unchanged.
Source copies, exact patch, archives, locks, feature graphs and artifacts are
retained in `target/evidence/prefix-count-candidate/`; this is a disposable
experiment, not an alternate supported engine or an automatically applied patch.

The candidate maintains one exact first-component count for compound indexes
whose first field is required Nat64 and is not the primary key. These narrow
eligibility rules select the experiment, not the eventual product type surface.
Each nonzero prefix has one record in the existing map: tag/entity/index/value
key (17 bytes) and a little-endian u64 count (8 bytes). Zero removes the record;
an absent record means zero only under the admitted, completely maintained
candidate format. Old `ICDBMF02` data refuses intact; isolated live/maintenance/
copy markers are `ICDBPFX1`, `ICDBPM01` and `ICDBPC01`, with no converter/reset.

Preparation folds old/new index memberships into signed net deltas, checks
underflow/overflow and publishes counts with the existing atomic row/index
commit. Same-prefix replacements have zero net count change. Private migration
inserts rebuild counts rather than copying source counters. The explicit
experimental `prefix_cardinality` lookup does not inspect row integrity; normal
fluent `count()` remains reachable and keeps its row-validating behavior. Both
paths are measured, preventing executor deletion from masquerading as savings.

IcyDB research at the frozen revision:
[`index/cardinality`](https://github.com/dragginzgame/icydb-legacy/blob/6d421e3601a3d71e42af23ea5fe6b168cb6ef2ac/crates/icydb-core/src/db/index/cardinality/mod.rs)
and its [regressions](https://github.com/dragginzgame/icydb-legacy/blob/6d421e3601a3d71e42af23ea5fe6b168cb6ef2ac/crates/icydb-core/src/db/index/cardinality/tests.rs)
require synchronized ownership, checked signed changes, nonzero retained
multiplicity and invalidation of incomplete evidence. Its optional heap projection
is bounded at 4,096 retained prefixes and can become unavailable rather than
rejecting writes. The candidate independently applies the signed-delta algorithm
to durable counters in one live state; it does not copy the heap cache, overlay,
watermark or generation machinery. It also does not inherit the optional-cache
space guarantee: durable space grows with distinct prefixes and there is no
eviction. Adding eviction would require an explicit availability contract.

Measured 2026-11-16, matched three-Nat64-field / one-index fixture, with the same
locked supplier graph and complete opening/admission/result-conversion interval:

| Operation | Current IC DB instructions | Candidate instructions | Change |
| --- | ---: | ---: | ---: |
| 32 individual inserts, total | 22,727,917 | 24,390,060 | +7.31% |
| Read/modify/replace, category changes | 831,021 | 931,209 | +12.06% |
| Read/modify/replace, same category | 827,013 | 836,347 | +1.13% |
| Read/modify/replace, identical value | 537,252 | 541,081 | +0.71% |
| Primary hit | 472,769 | 480,520 | +1.64% |
| First indexed listing | 773,046 | 785,459 | +1.61% |
| 512 rows, category-0 count (129 matches) | 7,795,079 scanned | 669,448 metadata | 11.64× fewer |

Legacy's metadata count for the same prefix costs 1,503,444 instructions: the
candidate uses 55.5% fewer in this fixture. Candidate metadata lookup grows from
482,928 at 32 rows to 669,448 at 512, so this is not a constant complete-call cost.
Scanned counts are still exercised separately against independent expected rows.
Insert overhead ranges from 3.07% to 13.82% across the 32 samples. Cycle debits
are in the logs; for the category-changing replacement they are 7,845,517 versus
7,945,705, including platform/transport costs. Query cycles are not inferred.

The candidate host is 287,548 raw / 262,459 code bytes versus control 279,593 /
255,692: **+7,955 raw / +6,767 code bytes**, including the extra metadata-query
endpoint and retaining scanned counts. Per-entity growth is not measured here.
At 512 rows both allocate 1,703,936 stable bytes; fitting four 25-byte counters
into existing allocation does not make them free. A separate native witness
stores 512 distinct counters, checks 12,800 logical key/value bytes and removes
them on last-row deletion. Physical reclamation or shrink is not inferred.

Four native tests pass final-state exchanges, same-prefix and changing-prefix
writes, last-row deletion, no-op/refusal backing preservation, exact counter bytes,
malformed/zero/missing-underflow/overflow cases, incompatible-format refusal,
reopen, high prefix cardinality and a chunked migration that changes categories
and row encoding. The target's independently expected counters match after
publication. Both control and candidate Wasm count journeys pass before/after
upgrades. The candidate also passes full-backing rollback at all 218 writes of
the selected replacement, real instruction exhaustion, growth refusal at ID 1700
and successful retry; the retry grows from 26 to 34 pages. No ordinary-write WAL
or second mutation executor is introduced.

**This is not ready for automatic adoption.** Product work still needs an explicit
counted-prefix declaration and schema identity, supported key/equality semantics,
and broader fan-out/growth envelopes. The candidate's maintenance pass validates
counter record shape, while the probe independently checks rebuilt multiplicities;
it does not yet supply a bounded, independent publication proof for every prefix
counter. Missing or well-formed but wrong metadata is not an integrity scan result.
Resolve that admission/validation contract before shipping the format. The
evidence supports investigating opt-in counts, not maintaining every possible
prefix or silently replacing fluent `count()`.

Final artifact SHA-256:

- Control: `586867f82339aef0a94d098048db728eb39c809cac22d5ddb9661b4257180759`.
- Candidate: `14c3960ea23fc41dbfecb860b7489d9ab6ec731721eb41ca051e5482c1429c12`.
- Legacy: `1ed815dfb58ef7e50747c163fbec2c1c7ed3c159bb8d2c6c3b7e926f77814b89`.

### Aggregate access-path control (0.19)

`make m2-aggregate-paths` retains the query matrix's populations, distributions,
thresholds, result oracle and upgrade checks. It compares the default primary
scan with explicit `using_index("category,id", &[])` for each IC DB aggregate.
Legacy executes its same public, automatically indexed query in both arms; the
private operation selector does not substitute another legacy execution lane.
All **3,072 executions / 1,536 matched pairs** pass. Both IC DB paths return
identical complete groups, and the backing remains unchanged.

Selected grouped-count instructions at 511 rows, amount threshold zero:

| Distribution / selection | Primary scan | Explicit index | Index / scan |
| --- | ---: | ---: | ---: |
| Balanced, all categories | 6,965,800 | 28,891,096 | 4.15× |
| Balanced, category 0 (127 rows) | 5,742,943 | 8,038,537 | 1.40× |
| Balanced, missing category | 5,404,490 | 758,725 | 0.14× |
| Skewed, all categories | 6,814,298 | 28,755,858 | 4.22× |
| Skewed, category 0 (415 rows) | 6,498,990 | 23,607,628 | 3.63× |
| Skewed, category 3 (32 rows) | 5,492,566 | 2,605,029 | 0.47× |
| Skewed, missing category | 5,403,706 | 753,820 | 0.14× |

This rules out an unconditional switch to the index, including for every category
equality predicate. The non-covering index fetches and validates owner rows;
the primary scan reads rows directly. The measured crossover depends on input
selectivity, layout and supplier, so it is not a constant to hard-code into the
planner. Keep explicit access selection and the current default. Any later
automatic choice needs a bounded information source and evidence across both
sparse and dense cases, while preserving admitted semantics and continuation.

Measured 2026-11-16 with the same compiler/locked graph as the query matrix.
The original matrix artifacts remain intact. New evidence lives in
`target/evidence/aggregate-paths/`, including `queries.csv`, `summary.tsv`, raw
results and source/build receipts. Hosts are 321,866 raw / 296,887 code bytes and
3,293,226 / 3,181,702 respectively. SHA-256:

- IC DB: `854dc15dfa3103429449034818d5c912bddc387ec53e27b122c8321b8a10981d`.
- IcyDB: `5402e8ab13bc2b714a160fd7ae9afaf09ea8fba1c5540c86d29180ca6f8fd295`.

### Ranked project listing

Run `make m2-ranked-listing` after `make m0-setup`. The installed records
benchmark host stores the same 128 synthetic items in four layouts. All secondary indexes
start with project and open state. The time and price
layouts append their respective fields. The equality layout ends at open state.
A fourth layout declares the price index first and the time index second.
All four run the same fluent query. SQLite independently filters integer
cents at the supplied inclusive ceiling and orders by update time and ID descending.
The following runs use a ceiling of 100.00.

| Query on installed Wasm | Calls | Returned | Examined / fetched | Handler instructions |
| --- | ---: | ---: | ---: | ---: |
| Ordered index, 20 results per page | 1 | 17 | 90 / 90 | 12,251,114 |
| Both indexes, 2 results and 4 candidates per page | 25 | 17 | 90 / 90 | 36,067,431 |
| Equality index and complete sort, best 2 | 1 | 2 | 90 / 90 | 11,876,367 |
| Equality index and complete sort, best 32 | 1 | 17 | 90 / 90 | 11,935,027 |

For a first page of two with a 128-candidate budget, each cell below gives
candidates examined / handler instructions. Each examined candidate required
one owner fetch. The time index can stop after two qualifying items. The price
index bounds the candidates by price and sorts the entire matching range.
The equality index must check the price on every candidate before sorting.

| Price ceiling | Matching items | Time index | Price index | Equality index | Both price and time |
| --- | ---: | ---: | ---: | ---: | ---: |
| 99.99 | 0 | 90 / 12,201,547 | 0 / 954,310 | 90 / 11,836,109 | 90 / 13,390,467 |
| 100.00 | 17 | 7 / 1,756,312 | 17 / 3,234,734 | 90 / 11,876,367 | 7 / 1,892,565 |
| 100.01 | 90 | 2 / 1,170,899 | 90 / 12,533,516 | 90 / 11,975,153 | 2 / 1,217,025 |

With both indexes available, automatic selection used the time order at all three
ceilings. The zero-match case exposes the cost of checking price as a residual
predicate. At 100.00 the dual-index traversal resumed through all 25 pages.

On 2026-11-21, all returned IDs and their order matched SQLite. Fourteen sparse
pages returned zero rows with a continuation. Complete sorting refused a work
budget of 90 and succeeded at 91, where it could observe exhaustion. Handler
instructions include opening the database on each call and mapping the result
to IDs. Transport encoding and decoding are outside the counter. The runner
saves the Wasm, build information and output in `target/evidence/ranked-listing`
under the qualification workspace.

### ID-ordered listings with a wider index (0.29.1 worktree)

The four-layout PocketIC fixture also lists open items for one project in ascending ID order, with a price ceiling that admits both stored prices. Each page allows two output rows and eight examined candidates. The driver follows every continuation and compares the complete ordered ID sequence with SQLite.

| Project matches out of 128 | Declared index | Owners fetched | Query calls | Total handler instructions |
| ---: | --- | ---: | ---: | ---: |
| 90 | (project_id, open) | 90 | 46 | 53,420,501 |
| 90 | (project_id, open, price) | 128 | 46 | 42,019,444 |
| 13 | (project_id, open) | 13 | 7 | 8,062,576 |
| 13 | (project_id, open, price) | 128 | 17 | 16,686,091 |

The narrower index orders each selected prefix by its owner ID. In the wider index, price varies within that prefix, so iterating it cannot deliver global ID order. The primary-key scan preserves pagination but visits all 128 owners. It cost fewer instructions on the dense project and more than twice as many on the sparse project. Reproduce with `make m2-ranked-listing`. The same fixture checks complete sorting at the current work boundary: 89 candidates refuse, and exactly 90 suffice for the SQLite top rows.

### Ranked listing planner qualification for 0.27.2

On 2026-11-22, two fresh PocketIC 16.1.0 installations ran the ranked-listing fixture above.
The baseline used the product crates at `v0.27.1` (`9c543d1`). The candidate added the
local planner changes. Both compiled the same benchmark source in the same directory with
Rust 1.100.0, the locked qualification workspace, the release profile and the
`ranked-listing` feature. Run `make m2-ranked-listing` to repeat the candidate workload.

| Workload on 128 seeded items | 0.27.1 handler instructions | Candidate handler instructions | Candidates / owner reads, baseline → candidate |
| --- | ---: | ---: | --- |
| Indexed listing, 17 results in one page | 12,321,262 | 12,322,592 | 90 / 90 → 90 / 90 |
| Same results across 25 bounded pages | 36,124,746 | 36,126,225 | 90 / 90 → 90 / 90 |
| Project 1, open, price ≤ 100.00, ID equal to project ID | 11,538,860 | 1,131,608 | 90 / 90 → 1 / 1 |

The fixed-owner workload supplies the project and open state as an explicit index prefix.
Only ID 1 qualifies. The candidate seeks its owner suffix and still evaluates the price.
SQLite verified the results on both builds. The instruction meter includes database open,
query execution and result mapping. It excludes Wire framing. Uncompressed benchmark Wasm
was 359,433 → 358,288 bytes, with a code-section payload of 330,794 → 329,649 bytes.
These sizes apply to the instrumented benchmark host.

### Unique index ordering before 0.26.12

On installed Wasm, the fixture selected the first three IDs ordered by a
present unique Decimal descending, then ID ascending. The 32 rows contained
28 distinct signed Decimal values and four absent values. SQLite ordered
integer cents independently. Both engines returned the same first three IDs.

| Release-profile records host | Examined / fetched | First-page handler instructions | Uncompressed Wasm bytes | Code section bytes |
| --- | ---: | ---: | ---: | ---: |
| v0.26.11 | 28 / 28 | 3,014,476 | 1,214,866 | 1,153,672 |
| 0.26.12 candidate | 3 / 3 | 580,939 | 1,215,335 | 1,154,141 |

The first request used the same work allowance of 64 and the same measured
console handler on both builds. The previous release sorted all qualifying
rows to select its top three. Its separate three-candidate request refused.
The candidate resumed its first-page cursor after a same-version upgrade and
returned all 28 IDs in SQLite order with a three-candidate allowance per
continuation. The test checked stable backing around reads on each side of
the upgrade. The 80.7% instruction reduction applies to the first page of
this fixture. The measured host grew by 469 bytes.

Run `make m2-sort-costs`. Set `IC_DB_UNIQUE_ORDER_CONTROL_WASM` to the
v0.26.11 records host built with `query-measurements` to repeat the control.
Both reported artifacts used the same source directory, lockfile and release
profile. The local artifacts and matched log are under
`qualification/target/evidence/unique-order-02612`.

### Equal inclusive bounds on ordered listings

On a 130-document PocketIC fixture, both builds requested the first 20 IDs in
descending score and ID order with a 512-candidate allowance. Both contained
the 0.26.12 unique-order change. Only the rule for equal inclusive bounds
differed. The same handler measured database open through projected page
construction. SQLite independently checked the IDs and tie order.

| Entry ID range and filter | Candidates before → after | Handler instructions before → after | Change |
| --- | ---: | ---: | ---: |
| 1 through 1, all documents | 129 → 20 | 18,244,319 → 3,237,936 | −82.3% |
| 1 through 1, published only | 41 → 80 | 5,927,694 → 11,545,441 | +94.8% |
| 1 through 2, published only | 41 → 41 | 5,932,981 → 5,948,478 | +0.26% |

Equal bounds let the candidate stream the score order of the `(entry_id, score)`
index. It returned a cursor in both single-entry cases. The driver resumed
with a five-candidate allowance until it reproduced the entire SQLite listing.
The control sorted its qualifying input and returned a complete top 20.
For the published-only listing, its publication index needed fewer owner reads
than the ordered path, which checked visibility on each visited row. With two
entry IDs, neither build could stream a global score order from that index.

The matched release-profile qualification host went from 1,215,402 to 1,215,322
uncompressed Wasm bytes. Run `make m2-listing-costs` to repeat the candidate
workloads. The matched artifacts and logs are under
`qualification/target/evidence/equal-range-02612`.

### Index choice for equal-bound listings

The same 0.26.12 engine ran the 130-document fixture with three index layouts.
The query fixed entry ID to one with equal inclusive bounds and requested the
first 20 IDs by descending score and ID. Index selection was automatic. The
SQLite oracle checked the first page and every continuation, including score
ties. Reads used the same 512-candidate initial budget and five-candidate
continuations. Each layout kept the fixture's other indexes.

| Score indexes declared | Published only: examined / instructions | All publication states: examined / instructions | Median toggle instructions | Seeded stable pages |
| --- | ---: | ---: | ---: | ---: |
| Entry, score | 80 / 11,545,441 | 20 / 3,237,936 | 1,703,291 | 5 |
| Both | 20 / 3,352,029 | 20 / 3,661,813 | 2,376,382 | 6 |
| Entry, published, score | 20 / 3,303,029 | 129 / 18,813,430 | 2,230,685 | 5 |

Every examined index entry fetched its owner. Both indexes together provided
live pages for both listings. With only the longer index, the all-states
query had to sort because publication state separates the score sequences.
It returned a terminal top 20. The control query spanning entry IDs one and
two returned the same terminal top 20 across all three layouts.

The write figures cover database open and the caller's read-modify-write for
a publication toggle, taking the median of three rounds. Stable pages are
64 KiB each. Reproduce the two alternative schemas with the existing
[additive](https://github.com/dragginzgame/ic-db/blob/b1af5b983d0ea9906e2800e7a5d0ef9f5b270edb/qualification/experiments/listing-compound-index.patch) and
[replacement](https://github.com/dragginzgame/ic-db/blob/v0.26.12/qualification/experiments/listing-replace-index.patch) experiments in a disposable
`v0.26.12` checkout, applying the additive patch first. Run `make m2-listing-costs` for each layout. The matched logs and
artifacts are under `qualification/target/evidence/compound-range-02612`.

### Filter costs before 0.26.11

The v0.26.10 engine and 0.26.11 candidate ran the same release-profile
qualification host, locked dependencies, fixture and driver on PocketIC.
The driver checks the answers and stable backing. Instructions cover database
open and execution inside each handler. Transport and installation are outside
the counter. Run `make m2-filter-costs` to repeat the candidate cases.

| Workload | v0.26.10 instructions | Candidate instructions | Change | Examined / fetched, old → new |
| --- | ---: | ---: | ---: | --- |
| ID list, count two matches | 519,982 | 530,280 | +2.0% | 3 / 3 → 5 / 0 |
| ID list, first match early | 353,058 | 413,530 | +17.1% | 1 / 1 → 2 / 1 |
| ID list, count one late match | 1,117,116 | 594,000 | −46.8% | 8 / 8 → 5 / 0 |
| ID list, first match late | 1,108,057 | 733,179 | −33.8% | 8 / 8 → 5 / 1 |
| Two empty titles among eight published documents | 981,010 | 306,570 | −68.8% | 8 / 8 → 2 / 0 |
| Ordinary validated amount scan, four matches | 339,206 | 339,191 | −0.004% | 6 / 6 → 6 / 6 |

Both ID fixtures supply the same five IDs against a fixed category on
`(category, id)`. An absent ID costs a probe. The earlier scan can find a row
on its first visit, while the candidate tests the missing ID zero first. The
late-hit fixture has seven index entries before the first matching ID. Direct
probes bound work by list length even as more intervening rows enter the index.

| Matched host | v0.26.10 Wasm / code bytes | Candidate Wasm / code bytes |
| --- | ---: | ---: |
| Broad query matrix | 388,017 / 358,951 | 389,686 / 360,488 |
| Records host with filter measurements | 1,221,419 / 1,160,453 | 1,214,805 / 1,153,675 |

Both versions used the same source directory for the size comparison, with
the current measurement host held fixed and the engine selected independently.
These are uncompressed whole-host sizes. Local Wasm and focused logs are in
`qualification/target/evidence/filter-costs-02611`.

The full matrix checked 2,340 IC DB reads per build across balanced and skewed
32-, 128- and 511-row fixtures, before and after upgrade. All outcomes agreed.
Candidate instruction changes ranged from -0.094% to +0.054%,
with a median of +0.011%. All 2,340 frozen IcyDB instruction counts
repeated exactly. The paired CSVs are in `query-matrix-02611-control` and
`query-matrix-02611-matched` under the same evidence directory.

### Bounded M2 closeout on PocketIC (0.27.6 worktree)

The closeout used the local query worktree after v0.27.5, Rust 1.100.0 and the locked release-profile canisters. The [design matrix](../docs/design/ic-db-system-design.md#m2-bounded-query-closeout) owns the supported compositions and refusals.

- **Selective groups.** `make m2-aggregate-paths` checked 3,072 results against independently computed groups across two engines, two distributions, three populations and two upgrade phases. All 1,536 pairs agreed. The table below gives grouped-count handler instructions (including open) on 511 skewed rows after upgrade with minimum amount zero. The default and explicit index arms used the same filtered input. The default arm can select an index in the current engine, so it cannot serve as a forced primary-scan control.
- **Contention and recovery.** With 96 rows and 12 candidates per advance, the exact sum completed in nine advances under unrelated, refused, trapped or same-value writes. A committed source change after step one invalidated all three explicit attempts. A fresh job after writes stopped returned 46,610. Of four deterministic source-write offsets, 0/4 jobs finished before the write at 12 candidates per step and 2/4 at 48. These are schedule outcomes, not estimates of production completion rates. The job and envelope probes also checked completed-page replay, cross-upgrade recovery, capacity refusal and bounded cleanup of 16 near-limit frames.
- **Complete sorting.** `make m2-sort-costs` verified mixed directions, ties, DISTINCT, work and byte refusal on installed Wasm and matched unique Decimal ordering against SQLite. One pre-upgrade mixed-direction top-32 projection examined 511 rows, returned 512 output bytes and used 9,178,371 instructions. The separate 511-work sorted DISTINCT case refused without returning a prefix.

| Category matches | Default IC DB | Explicit IC DB index | Frozen IcyDB |
| ---: | ---: | ---: | ---: |
| 0 | 862,481 | 867,368 | 2,120,179 |
| 32 | 4,830,602 | 4,834,049 | 5,153,376 |
| 415 | 50,296,356 | 50,286,236 | 32,123,807 |

**Reachable fluent code.** `make m2-query-growth` installed and exercised seven host variants. With one entity, moving from one fluent shape to eight added 1,251 uncompressed Wasm bytes (344,239 to 345,490). Adding eight application mapping sites to the eight-shape host added 1,703 bytes. Keeping eight shapes per entity, the 8-entity host measured 374,667 bytes and the 32-entity host 482,773 bytes. That is 4,168 bytes per added entity from 1 to 8 and 4,504 from 8 to 32. The 32-entity figure comes from a size-only build with `retained-host,fluent-shapes,entities-32`. The roughly 2 KB objective and 4 KB comparison ceiling remain open for adoption.

For this run, the aggregate-path and growth drivers kept their raw evidence under `qualification/target/evidence/aggregate-paths-0276-closeout/` and `query-growth-0276-closeout/` respectively. Set `IC_DB_QUERY_MATRIX_DIR` and `IC_DB_QUERY_GROWTH_DIR` to select separate output directories on a rerun.

### Query matrix on the 0.29.1 worktree

At `494f014` plus the recorded qualification changes, the two installed hosts produced all 4,680 expected outcomes before and after upgrade. Every case on both engines repeated its 0.28.1 handler instruction count exactly. Among the 1,908 successful pairs IC DB used fewer instructions in 1,670, with an upper median IC DB / legacy ratio of 0.389. The largest disadvantage was the owner-validated count of the dense category after upgrade at 511 rows (49,155,061 versus 1,554,501 instructions). The 432 expected legacy sort refusals are excluded. [Family medians and ranges shared by both runs](measurements/0.28.1-query-matrix.tsv)

The raw query-host Wasm sizes were 415,929 bytes for IC DB and 3,295,349 for frozen IcyDB `6d421e3`. Reproduce with `IC_DB_QUERY_MATRIX_DIR="$PWD/qualification/target/evidence/query-matrix-0291" make m2-query-matrix`. The receipt includes per-call results, both Wasm files, the compiler, lockfile and source diff. Growth and schema-owner experiments now compile their generated variants in disposable target directories. Sharing compiled artifacts previously allowed the scalar baseline host to pick up a growth fixture’s generated schema.

#### Unfiltered fluent count admission (0.29.1 worktree)

A plain synchronous `.count()` checks the common request limits and calls the existing typed cardinality read. The store verifies that the entity belongs to its schema. This avoids constructing a row traversal plan and hashing a continuation binding for an operation that visits zero candidates. Every other request shape goes through the existing planner, including filters that can be proven true only after admission.

Two `make m2-count-paths` runs used identical fixture data and qualification settings. Each run verified 384 answers across IC DB and frozen IcyDB. The IC DB figures below are median canister instructions including database opening, across balanced and skewed inputs before and after upgrade.

| Rows | Plain count before | Plain count after |
| ---: | ---: | ---: |
| 32 | 497,336 | 480,669 |
| 128 | 524,160 | 507,144 |
| 511 | 642,341 | 624,858 |

All 12 plain counts saved between 16,515 and 17,883 instructions. The other 180 IC DB controls took 19–67 additional instructions. The stripped count-profile host grew from 392,128 to 392,412 bytes. The comparison concerns synchronous fluent counts. Retained jobs still bind requests to their original input and revision.

#### Order admission for filtered counts (0.29.1 worktree)

An aggregate without a requested row order or explicit index starts from the primary path. Its terminal can then select a covered index or validated row traversal using the admitted predicates. Returning that initial path before testing for a single primary-key match avoids testing equality solely to establish row order. Explicit index admission, predicate validation, work accounting and retained query bindings keep their existing owners.

Compared with the preceding plain-count build, the installed count matrix produced the same 384 answers across both engines. All 36 automatic category counts saved 801 instructions each. Adding the minimum amount predicate saved 1,973 per call for both automatic and owner-validating counts (72 calls). The 72 explicit-index controls cost seven extra instructions each. All 12 bare counts and 192 frozen IcyDB measurements repeated exactly. The stripped IC DB count-profile host grew by 212 bytes, from 392,412 to 392,624. These are fixed planning costs per call, including the same database opening workload in both measurements.

#### Ordinary fluent counts and the default work budget

The broad matrix’s 31.62× case uses explicit owner validation. In the count-profile host, ordinary `.count()` automatically selects a covered index range for the same category equality. Frozen IcyDB `6d421e3` serves that equality from maintained cardinality metadata. These handler instructions include opening the database, with 511 rows settled after upgrade and an explicit 512-candidate IC DB work limit.

| Indexed category | Matches | Fluent count | Owner-validated count | Legacy maintained count |
| --- | ---: | ---: | ---: | ---: |
| Balanced, 3 | 128 | 1,728,088 | 16,601,471 | 1,497,435 |
| Skewed, 0 | 415 | 3,819,188 | 49,371,781 | 1,553,991 |
| Skewed, 3 | 32 | 1,044,317 | 4,725,599 | 1,561,362 |
| Skewed, 99 | 0 | 836,225 | 836,503 | 1,559,694 |

A separate control omitted the work limit. The balanced category with exactly 128 matches completed under the default allowance. The skewed category with 415 matches returned `Error::Limit` without a partial answer. An unfiltered count returned all 511 from metadata. These checks passed before and after upgrade, with stable backing preserved. An application can use a larger explicit work limit for a known bounded range. The measurements do not justify maintaining additional counters for every indexed prefix.

Reproduce with `IC_DB_COUNT_EVIDENCE_DIR="$PWD/qualification/target/evidence/count-paths-0291-default-budget" make m2-count-paths`. [All 36 equality-prefix comparisons](measurements/0.29.1-prefix-counts.csv)

**Finishing a dense count across updates.** On the 0.29.1 worktree, `make m4-lifecycle` seeded the Canic host with 511 items, 415 belonging to one parent. The application started a retained count with that parent equality and supplied the same predicate on each advance. With a budget of 128 candidates per advance and a quiet source revision, four advances returned the exact count of 415. The driver computed the expected answer from the seed tuples.

Starting and advancing took five update calls, 11,870,740 handler instructions in total, 2,820,058 instructions at peak and 47,193,460 cycles debited. Explicit cleanup took a sixth update and 223,500 handler instructions, excluded from those totals. The single-call profile above uses a different host and schema. A caller choosing retained work owns the handle and must handle source invalidation.

Two unfinished counts then selected different parents on the same item entity. Each advanced once with a 64-candidate budget. Inserting one item for the smaller parent invalidated both jobs on their next advance. After explicit cancellation and restart, the counts finished at 415 and 97. The larger parent’s count stayed at 415 throughout. A frequently updated parent can therefore interrupt another parent’s retained count even when their index ranges are disjoint.

#### Retained count at the end of an index range

On the 0.30.0 engine, the mounted Canic fixture ran a retained count for each of three parent IDs against the same 511 items. For each ID it used the same equality predicate and a budget of 128 candidates per advance, first with the default primary scan, then with the existing `parent,id` index prefix. Expected counts came from the seed tuples.

| Matches | Access path | Candidates | Advances | Start + advance instructions | Peak handler instructions | Start + advance cycles |
| ---: | --- | ---: | ---: | ---: | ---: | ---: |
| 415 | Default primary scan | 511 | 4 | 11,904,043 | 2,819,896 | 47,237,262 |
| 415 | Parent index | 415 | 4 | 62,548,718 | 19,259,292 | 97,882,274 |
| 96 | Default primary scan | 511 | 4 | 11,873,367 | 2,813,760 | 47,205,915 |
| 96 | Parent index | 96 | 1 | 15,617,205 | 14,690,317 | 29,711,598 |
| 0 | Default primary scan | 511 | 4 | 11,852,468 | 2,812,619 | 47,185,282 |
| 0 | Parent index | 0 | 1 | 2,151,395 | 1,224,507 | 16,245,681 |

The index path fetches and validates each matching owner row. For 415 matches this made the default scan cheaper. For 96 matches the index finished in one advance and saved 37% of the cycles, while its peak handler instructions were 5.2 times higher. The empty index range finished in one advance with the lowest peak. Cycle totals exclude seeding and cleanup. These measurements concern retained exact counts. Ordinary single-call counts can use covered index entries.

For the 415-match case, after three advances of 128, the primary scan finished with exactly 127 more work units and the index scan with exactly 31. Giving either path one unit less returned `Running`; one final unit returned 415. The adjacent parent's entries required no additional advance. Reproduce with `make m4-lifecycle`.

With the parent fixed at 96 matches, lowering the index work budget spread owner validation across more updates. Every run returned exactly 96.

| Index candidates per advance | Advances | Peak handler instructions | Start + advance cycles |
| ---: | ---: | ---: | ---: |
| 128 | 1 | 14,690,317 | 29,711,598 |
| 48 | 2 | 8,278,604 | 38,089,574 |
| 32 | 3 | 5,906,852 | 46,223,958 |
| 24 | 4 | 4,766,973 | 54,631,918 |

At work 48 the peak fell 44% from the work-128 index run, and total cycles remained 19% below the default primary scan at work 128. At work 32 the cycle advantage narrowed to 2%. At work 24 the index used more cycles than the primary scan and its peak remained higher. These are fixture measurements at fixed selectivity.

The native `retained_index_count_preserves_checkpoint_on_invalid_owner` test checkpoints the first of three index entries, then injects two faults at the last entry in turn. Its owner is first missing, then present under the correct primary key with an indexed field outside the selected range. A primary-key lookup confirms each condition. An ordinary covered count returns three in both cases. Each retained advance processes one healthy entry before returning `Corrupt` and preserves the full stable backing. After the fixture restores the original owner bytes, retrying the same sequence completes at three without double-counting.

#### Retained count under writes to another parent

On IC DB 0.30.1, `make m4-lifecycle` counted parent 2's 96 items among 511. In each schedule the driver started a fresh job, allowed up to 0, 1, 2 or 4 advances, then incremented the score of item 1, which belongs to parent 1. This committed write changed the item entity's revision while leaving all 96 matches intact. Each unfinished job received one further advance to observe invalidation. Each completed job returned exactly 96.

Cells show **millions of cycles charged** for starting the job, advancing it through completion or invalidation, and explicitly cancelling its handle. The balance deltas exclude the interleaved write. The last column gives the largest handler instruction count observed in any one job call across the four schedules.

| Path and work per advance | Write before first advance | After 1 opportunity | After 2 opportunities | After 4 opportunities | Peak instructions |
| --- | ---: | ---: | ---: | ---: | ---: |
| Primary scan, 128 | 23.23 invalidated | 32.91 invalidated | 42.80 invalidated | 54.52 complete | 2.82M |
| Parent index, 48 | 23.24 invalidated | 38.05 invalidated | 45.41 complete | 45.39 complete | 8.30M |
| Parent index, 128 | 23.24 invalidated | 37.02 complete | 37.02 complete | 37.02 complete | 14.71M |

One quiet advance sufficed with the index at 128, two at 48, and four with the primary scan. Even invalidation before the first advance cost about 23.2M cycles for start, detection and cleanup. These fixed message schedules establish the required quiet interval in advance opportunities. Estimating an application's completion rate requires its actual write timing and job budget.

**Per-update costs.** The same 12 schedules measured 45 job updates. For each update the driver recorded the host's handler instruction count and the canister balance debit. For every attempt it checked that the individual debits summed to the whole job debit with the interleaved application write excluded. Invalidation is the advance that detects a changed revision before scanning further.

| Update | Calls | Peak handler instructions | Observed cycles per call | Calls over 10M instructions | Calls over 10M cycles |
| --- | ---: | ---: | ---: | ---: | ---: |
| Start | 12 | 928,053 | 7,934,502–7,942,415 | 0 | 0 |
| Primary scan advance, work 128 | 7 | 2,815,265 | 9,672,405–9,894,706 | 0 | 0 |
| Parent index advance, work 48 | 5 | 8,296,307 | 14,806,776–15,374,071 | 0 | 5 |
| Parent index advance, work 128 | 3 | 14,713,315 | 21,788,004–21,793,298 | 3 | 3 |
| Detect invalidation | 6 | 933,348 | 8,004,781–8,012,931 | 0 | 0 |
| Cancel and clean up | 12 | 224,323 | 7,288,467–7,289,277 | 0 | 0 |

All observed primary-scan calls met both per-call targets, with four quiet advances required to finish. The work-48 index finished in two quiet advances and met the handler instruction target, but every scanning advance exceeded the cycle target. The work-128 index finished in one quiet advance and exceeded both. This measures retained update calls on the mounted PocketIC host. Ordinary read-only queries require their own measurements.

#### Ordinary query calls on the mounted host

The 0.30.1 engine served 11 read-only `db_query` calls on the same mounted Canic fixture with two parents and 511 items. Each measurement covers opening the store, executing the query and constructing the handler result. It excludes endpoint transport. The largest observed handler cost was 3,932,377 instructions. This harness cannot attribute a cycle debit to an individual query call.

| Operation | Candidates examined | Owner rows fetched | Result | Handler instructions |
| --- | ---: | ---: | --- | ---: |
| Parent by primary ID, hit / miss | — | — | 1 / 0 rows | 692,543 / 692,336 |
| Parent by unique code, hit / miss | — | — | 1 / 0 rows | 854,986 / 701,255 |
| Indexed count, empty range | 0 | 0 | 0 | 719,548 |
| Indexed count, smaller range | 96 | 0 | 96 | 1,519,045 |
| Indexed count, dense range | 415 | 0 | 415 | 3,932,377 |
| Listing, first page / continuation | 2 / 2 | 2 / 2 | 2 / 2 IDs | 906,320 / 939,546 |
| Sparse listing, empty first page / continuation | 8 / 5 | 8 / 5 | 0 / 2 IDs | 1,671,832 / 1,343,602 |

Point lookups return an optional row and expose no traversal counters. Each count returned one scalar and explicitly allowed 512 candidates so the dense case could finish. The listing selected IDs in parent and ID order, with two results per page and the application's eight-candidate allowance. Raising the minimum score to 12 produced the empty first page; its cursor resumed to return IDs 12 and 16. The driver verified counts and listing IDs against the seed tuples. Reproduce with `make m4-lifecycle`.

### Query matrix on 0.28.1

Released IC DB `3270aae` and frozen IcyDB `6d421e3` ran 195 query cases across two data distributions, three populations and two settled phases (before and after upgrade). All 4,680 outcomes matched the independent oracle, including 432 bounded sorts that legacy refused. Of the 1,908 successful pairs, IC DB used fewer handler instructions in 1,670 and more in 238. The upper median paired IC DB / legacy ratio was 0.389. Each case has equal weight in this comparison. [All family medians and ranges](measurements/0.28.1-query-matrix.tsv).

The IC DB host measured 416,272 uncompressed Wasm bytes and legacy measured 3,295,334. Against the earlier 0.27.6 worktree, the IC DB artifact grew by 13,584 bytes. The upper median instruction change across IC DB's 2,340 reads was a 0.31% reduction. All legacy instruction counts repeated exactly. These are whole-host measurements with SQL disabled. The broad host's populated prefix-count case validates owners; default automatic counts have a [separate comparison](#dense-grouped-count-on-0278).

#### Grouped count with a compound range index

A disposable schema added `(category, amount, id)` alongside the existing `(category, id)` index. The automatic arm ran the same fluent query as the released host. The explicit arm selected the new index with the available category prefix. Both retained owner validation. The driver checked count, sum, minimum and maximum against independent tuples. All 1,536 aggregate pairs passed across both profiles, all three populations and upgrades.

Below are handler instructions after upgrade for 511 skewed rows. The dense category contains 415 items. The amount threshold determines how many contribute to its count.

| Minimum amount | Matches | Released IC DB | Extra index, automatic | Extra index, explicit | Frozen IcyDB, original schema |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 0 | 415 | 50,144,938 | 54,788,272 | 54,922,027 | 32,123,807 |
| 500 | 208 | 49,906,496 | 27,953,687 | 27,943,389 | 31,436,391 |
| 950 | 23 | 49,744,829 | 3,938,521 | 3,928,524 | 30,819,580 |
| 1,001 | 0 | 49,777,077 | 819,316 | 809,358 | 30,678,680 |

At minimum 950 the automatic query used 92.1% fewer instructions with the extra index. At minimum zero it used 9.3% more. With no selected category and minimum 950, automatic execution used 8.08M instructions on the two-index host; forcing the compound index cost 67.38M. The leading equality makes the amount range useful. The extra index also increased total handler instructions for skewed inserts 129–511 from 571,378,930 to 696,765,101 (+21.9%). These are alternative schema costs on the same IC DB workload; legacy ran only its original schema. Keep this index a schema-author choice. The broad comparison and this probe measure instructions, not latency.

Reproduce the release with `make m2-query-matrix`. Apply the [qualification-only index patch](https://github.com/dragginzgame/ic-db/blob/2191fc8c7dc35d8f77f49a0cf0f92a8741fed2dd/qualification/experiments/group-category-amount-index.patch) in a disposable checkout of `2191fc8` and run `make m2-aggregate-paths` for the two-index host. Local run directories are `qualification/target/evidence/m4-query-matrix-0281` and `m4-group-range-0281`.

#### Replacing a row with a compound range index

After the final 511-row skewed read matrix, the driver reads and replaces row 1 three times through the installed update endpoint. The amount first crosses the listing threshold of 950, then the category changes, then the caller repeats the same replacement. After each update, the driver checks primary lookup and grouped counts in both affected categories at minimums 0 and 950 using automatic and explicit access paths. Replaying the replacement preserves the entire IC DB stable backing in both configurations.

| Replacement | IC DB instructions, original / extra index | IC DB update cycles, original / extra index | Frozen IcyDB instructions, original schema |
| --- | ---: | ---: | ---: |
| Amount 370 → 990, category 0 | 1,465,407 / 2,580,859 | 8,482,792 / 9,598,351 | 3,014,713 |
| Category 0 → 3, amount 990 | 1,879,567 / 2,695,684 | 8,896,952 / 9,713,176 | 3,549,430 |
| Repeat the last value | 837,404 / 865,099 | 7,854,789 / 7,882,484 | 2,034,295 |

The extra index raised the cost of changing only the amount by 1.12M handler instructions (+76.1%) and 13.2% in whole-update cycles. For this fixture, one dense-category read at minimum 950 saved 45.81M instructions, approximately the added handler work of 41 such replacements. That comparison is specific to these read and write shapes. Legacy's separately measured startup/settling call after each write took 3.75M, 5.35M and 1.20M additional handler instructions respectively. Each row in the table is one update per configuration.

Run `make m2-aggregate-paths` with and without the fixture patch to repeat the writes. The paired logs and exact Wasm hashes are under `qualification/target/evidence/m4-group-write-{query-matrix,group-range}-0281/`.

### Dense grouped count on 0.27.8

Released engine `03e42b4` and frozen IcyDB `6d421e3`, SQL disabled. Both fixtures used the same deterministic rows and independent tuple oracle. The table gives handler instructions including database opening, settled after upgrade on 511 skewed rows. Category 0 contains 415 rows, category 3 contains 32 and category 99 is absent.

| Operation | Rows matching | IC DB | Frozen IcyDB |
| --- | ---: | ---: | ---: |
| Unfiltered scalar count | 511 | 651,507 | 1,465,946 |
| Automatic scalar count, category 0 | 415 | 3,822,013 | 1,553,991 |
| Automatic scalar count, category 0 and amount ≥ 0 | 415 | 3,840,345 | — |
| Owner-validated scalar count, same predicates | 415 | 50,054,913 | — |
| Group by category and count, same predicates | 415 | 50,124,958 | 32,123,807 |
| Group by category and count, category 3 and amount ≥ 0 | 32 | 4,821,112 | 5,153,376 |
| Group by category and count, category 99 and amount ≥ 0 | 0 | 862,671 | 2,120,179 |
| Group by category and count, all categories and amount ≥ 0 | 511 | 8,494,020 | 40,641,571 |

Amount is required Nat64, so every row satisfies the zero lower bound. Automatic scalar count can answer from covered keys. Grouped execution checks the owners. The validated scalar and grouped totals differ by 70,045 instructions (0.14%) across separate benchmark hosts. This comparison locates the expensive execution path without assigning an exact cost to the reducer. Forcing the category index for all 511 rows raised the IC DB grouped cost from 8,494,020 to 62,001,507. Dense and sparse inputs need different tradeoffs. These results give no reason to weaken grouped integrity checks or introduce a fixed selectivity threshold.

Legacy's scalar controls for the filtered cases call its maintained exact category count. The two omitted legacy cells would measure that same terminal again. Legacy's grouped cells execute the full predicates. All 1,536 aggregate pairs and 192 count-control pairs agreed with their expected answers before and after upgrade. Reproduce from the repository root:

```sh
IC_DB_QUERY_MATRIX_DIR="$PWD/qualification/target/evidence/aggregate-paths-0278" make m2-aggregate-paths
IC_DB_COUNT_EVIDENCE_DIR="$PWD/qualification/target/evidence/count-paths-0278-final" make m2-count-paths
```

### Matched per-entity Wasm growth

The IC DB budget is 8,192 uncompressed Wasm bytes per added reachable entity. The paired qualification checks each workload separately across the 24 added entities from 8 to 32. Older receipts use the budget in force when they were recorded.

#### Fluent page reads against DB 0.52.6

The baseline was `db-v0.52.6` at `88eefbf`. Both builds used the locked qualification release profile, one indexed three-field entity layout and the same runtime-selected operations. The candidate shares the database borrow in page reads and keeps the by-value `limit` step out of typed callers. Run `make m4-indexed-growth` to build and install the uniform variants.

| Operations per entity | Baseline bytes per added entity | Revised bytes per added entity | Whole 32-entity Wasm, before → after |
| --- | ---: | ---: | ---: |
| Insert and primary lookup | 1,518 | 1,518 | 347,125 → 347,125 |
| Add one fluent query shape | 2,219 | 2,117 | 444,807 → 442,040 |
| Add eight fluent query shapes | 5,808 | 5,364 | 556,224 → 545,750 |

With eight query shapes the single-entity build grew by 548 bytes and the eight-entity build grew by 177 bytes. The 32-entity build saved 10,474 bytes, all in the code section. A separate control using Nat32 categories on alternating entities and Nat64 on the others reduced the eight-shape slope from 5,751 to 5,305 bytes per entity. Each installed artifact passed the independent row oracle for every entity and reachable shape.

The driver sampled canister balance deltas on the last entity of the 8- and 32-entity eight-shape builds. Each fluent update cost 656–732 additional cycles (under 0.01%). The sampled insert and point-read charges matched the baseline on both layouts.

#### Generated row encoding and index-key extraction

With the fluent page change above as the baseline, keeping the generated row encoder and key extraction in separate functions allowed equivalent entity layouts to share their code. The same nine installed variants used the same release profile and exercised every indexed query and write against the row oracle.

| Reachable operations | Before, bytes per added entity | After, bytes per added entity | Whole 32-entity Wasm, before → after |
| --- | ---: | ---: | ---: |
| Insert and primary lookup | 1,518 | 1,255 | 347,125 → 339,238 |
| Add one fluent query shape | 2,117 | 1,857 | 442,040 → 434,143 |
| Add eight fluent query shapes | 5,364 | 5,103 | 545,750 → 537,829 |

The slope uses the 8- and 32-entity artifacts. The single-entity builds grew by 184–207 bytes. With alternating Nat32 and Nat64 categories, the eight-shape slope fell from 5,305 to 5,047 bytes per entity. Across both layouts the sampled inserts cost 498–499 additional cycles (under 0.007%), and sampled point reads and fluent queries used 10 fewer cycles each.

#### Sharing batch preparation and typed page reads

The next comparison uses the generated row codec result above as its baseline. The batch shares its encoded-row size check and mutation preparation across entity types. The fluent builder carries the entity descriptor into the typed page read. Encoding and index-key extraction still use the entity's generated methods.

| Reachable operations | Before, bytes per added entity | After, bytes per added entity | Whole 32-entity Wasm, before → after |
| --- | ---: | ---: | ---: |
| Insert and primary lookup | 1,255 | 1,173 | 339,238 → 336,833 |
| Add one fluent query shape | 1,857 | 1,819 | 434,143 → 433,126 |
| Add eight fluent query shapes | 5,103 | 4,800 | 537,829 → 528,609 |

The single-entity artifacts grew by 251, 1,977 and 2,001 bytes respectively. All three eight-entity artifacts shrank. Alternating Nat32 and Nat64 categories reduced the eight-shape slope from 5,047 to 4,744 bytes per entity and saved 8,925 bytes at 32 entities. PocketIC verified all 18 artifacts against the row oracle. Across the two layouts, the sampled inserts cost 71–72 additional cycles, primary lookups 10, and fluent queries 28–32. Every increase was below 0.001% of the measured call.

#### Batch writes at 128 entities

The write path now prepares the encoded bytes and index keys together. Compatible entity layouts can share that function. The common batch function handles its result and stages the mutation. This removes the indirect callback previously used to extract keys after checking the encoded row size.

| Operations | Previous bytes per added entity, 8–32 | Revised bytes per added entity, 8–32 | Whole 32-entity Wasm, before → after |
| --- | ---: | ---: | ---: |
| Insert and primary lookup | 1,173 | 1,096 | 336,833 → 334,592 |
| Add one fluent query shape | 1,819 | 1,743 | 433,126 → 430,874 |
| Add eight fluent query shapes | 4,800 | 4,724 | 528,609 → 526,357 |

At 128 entities the eight-shape Wasm fell from 950,304 to 941,785 bytes, saving 8,519 bytes. Both capacity builds use eight fixture dispatch functions, each serving 16 entities. A single function containing all 1,024 fluent call sites exceeded the IC's per-function complexity limit at install. The nine smaller workloads retain their original dispatch. Compare the capacity builds directly to each other.

The single-entity uniform builds grew by 120–131 bytes. With alternating Nat32 and Nat64 categories, the eight-shape slope fell from 4,744 to 4,670 bytes per added entity. PocketIC exercised inserts, primary lookups and all reachable fluent shapes for every entity in both revised layouts, including the capacity builds. In the uniform fixture, sampled inserts cost 801 more cycles at 8 and 32 entities and 805 more at 128 (under 0.011% per call). Sampled primary lookups and fluent queries had identical cycle charges before and after.

#### Historical 0.29.1 and 0.28.2 comparisons

The isolated 0.29.1 worktree run installed and exercised all 18 variants. From 8 to 32 entities, IC DB added 1,521 bytes per entity for insert and lookup, 2,415 with one indexed listing, and 5,818 with eight listings (rounded). Frozen IcyDB added 4,337, 5,399 and 9,695 bytes respectively. All six slopes repeat the earlier comparison to the nearest byte. The ordinary legacy matrix host also rebuilt byte-for-byte identically while the disposable growth workspace compiled its own schema. [Current artifact sizes and hashes](measurements/0.29.1-matched-growth.tsv)

`make m4-matched-growth` compares the 0.28.2 worktree (runtime from `3270aae`) with frozen IcyDB `6d421e3` on the same logical workload. Each subject has one store, one application update endpoint and 1, 8 or 32 entities. Every entity exposes insert and primary lookup on three Nat64 fields with one compound index on `(category, id)`. The host selects the entity and operation from the request. Both engines use the locked qualification release profile with size optimization, fat LTO and stripped symbols.

The one-shape build adds the first two rows of a category in ascending ID order. The eight-shape build also exercises five amount comparisons and inclusive lower and upper ID bounds. Each shape has a separate typed terminal per entity and returns the same row tuple on both engines. This uses a common subset of their fluent APIs. The earlier IC DB fixture includes replace, delete, direct pages and other query shapes, including a sort on an unindexed field. Its 4,519-byte slope describes that different application. [Earlier workload](#reachable-queries-per-entity-on-0280)

| Reachable operations | IC DB bytes per added entity, 8–32 | IcyDB bytes per added entity, 8–32 | IC DB reduction |
| --- | ---: | ---: | ---: |
| Insert and lookup | 1,521 | 4,337 | 64.9% |
| Add one indexed listing | 2,415 | 5,399 | 55.3% |
| Reach eight indexed listings | 5,818 | 9,695 | 40.0% |

With eight shapes, the total raw modules at 32 entities were approximately 532 KB and 3,385 KB respectively. The slope is the difference between the complete 32- and 8-entity modules divided by 24. It includes codecs, entity metadata, typed query and write paths and fixture dispatch. It neither attributes those bytes to one subsystem nor predicts a deployment with distinct application schemas.

PocketIC exercised every entity and shape. Each entity held overlapping keys, a distinct amount offset and a row outside the selected category. The driver checked primary lookup and ordered two-row results against independent tuples at two thresholds. The legacy host advanced its journal after each group of inserts, as required for write progress. This comparison measures uncompressed Wasm growth. It does not measure call latency, cycles or upgrade cost. [Artifact sizes, code-section sizes and SHA-256 identities](measurements/0.28.2-matched-growth.tsv)

### Reachable queries per entity on 0.28.0

The retained host in `make m2-query-growth` exposes one exercise endpoint. All builds include writes, point lookup, primary paging and secondary-prefix reads. Each fluent variant adds the same query call sites to every entity. Input and output types, index declarations and release profile stay fixed.

| Operations reachable per entity | 1 entity, Wasm bytes | 8 entities | 32 entities | Bytes per added entity, 8–32 |
| --- | ---: | ---: | ---: | ---: |
| Direct operations | 290,977 | 308,953 | 373,342 | 2,683 |
| Direct plus one fluent shape | 356,697 | 381,054 | 464,630 | 3,482 |
| Direct plus eight fluent shapes | 357,904 | 387,419 | 495,885 | 4,519 |

Making seven more shapes reachable adds 1,207 bytes in the single-entity host and 31,255 bytes in the 32-entity host. From 8 to 32 entities, those shapes account for about 1,037 additional bytes per added entity. The single-entity result therefore understates the cost of repeating fluent call sites across a schema. These are differences between whole linked modules, including fixture dispatch, typed wrappers and inlining. They do not identify a duplicated planner or executor.

All eleven variants were installed on PocketIC. The driver checked writes and reachable operations against independent tuples, then upgraded each host and checked reopening and replacement.

**Attribution at 32 entities.** For each of the two fluent builds, rebuild only the final canister with `cargo rustc` in the same release profile and append `-- -Cstrip=none -Cdebuginfo=0`. Both diagnostic artifacts matched their installed controls byte for byte across all non-custom sections. The table counts named Wasm function bodies, including inlined callees. A zero indicates that the compiler emitted no separately named body in that build.

| Source of linked size difference | One shape | Eight shapes | Difference |
| --- | ---: | ---: | ---: |
| Fixture dispatch, including inlined application and database code | 99,808 | 118,727 | +18,919 |
| Separately emitted typed `Query::fetch` bodies | 0 | 11,776 | +11,776 |
| Shared `fetch_rows` body | 15,197 | 15,197 | 0 |
| Shared `Plan::admit` body | 13,747 | 13,747 | 0 |
| Remaining functions, section metadata and data | | | +560 |
| Whole module | 464,630 | 495,885 | +31,255 |

The eight-shape build has one 368-byte `fetch` wrapper per entity. Only two byte positions vary across all 32 bodies. Together the dispatch and separately emitted wrappers explain 98.2% of the observed increase. The table cannot separate typed application logic from database work inlined into dispatch or predict how much a refactor would save. The [earlier specialization experiment](#deeper-specialization-investigation-018) also measured execution costs when changing the typed boundary. The evidence supports keeping the shared executor and measuring any future wrapper change against both size and read cost.

Frozen IcyDB measured 4,466 bytes per entity in its own reachable-operation fixture (`6d421e3`, `docs/design/archive/0.250-generated-entity-specialization-reduction/0.250-landing-slice-6-receipt.md`). Its entity count and operations differ. IC DB's roughly 4 KB comparison ceiling remains open for the eight-shape workload. The [earlier symbol attribution](#application-workload-and-wasm-growth-on-storage-078) provides context for investigating the typed call sites.

### Fetch wrapper experiments on 0.28.1

Four runs of `make m2-query-growth` compared the released source at `3270aae` with three private changes to the fetch boundary. Each run installed all eleven builds and checked their reachable queries, upgrades and read/replace journeys. The table reports total uncompressed Wasm and warm filtered-query instructions after opening (mode 10). The host holds a direct database reference. Session borrow lifetime was reviewed separately in the Rust implementation.

| Fetch implementation | 32 entities, one shape (bytes) | 32 entities, eight shapes (bytes) | Warm instructions, eight shapes | 8–32 entity slope, eight shapes (bytes/entity) |
| --- | ---: | ---: | ---: | ---: |
| Released | 464,694 | 495,949 | 273,440 | 4,519 |
| Acquire and release the query source inside raw fetch | 459,364 | 491,387 | 273,395 | 4,376 |
| Move full-entity fetch and decoding into a typed helper | 465,530 | 495,981 | 273,448 | 4,520 |
| Return the active read guard alongside the raw page | 461,701 | 493,052 | 273,941 | 4,414 |

The first prototype changes when a session can be borrowed for writing. The released entity terminal holds the read guard through `Entity::decode`; the prototype releases it after raw traversal. The typed helper preserves that lifetime but increases both size and work on the 32-entity host. Returning the guard preserves the lifetime and saves 2,897 bytes at 32 entities, while the single-entity eight-shape host grows by 441 bytes and its warm filtered read takes 534 additional instructions. Each version measured 16,534,749 cycles for the 32-entity eight-shape read/replace journey. Keep the existing implementation. All three prototypes still exceed the roughly 4 KB per-entity comparison ceiling.

The four local receipts under `qualification/target/evidence/` are `m4-fetch-source-control`, `m4-fetch-source-candidate`, `m4-fetch-typed-boundary` and `m4-fetch-retained-guard`. Each contains the exact source diff, Wasm artifacts and per-mode results.

#### Conditional listings with a shared fetch

The 0.28.2 worktree tested two ways to share code in the eight-shape IC DB host. The first forced the concrete `Request::default` initializer out of line. The second used the released engine and changed only the application: each branch built its query and a single `.fetch()` consumed the selected builder. Filters, ordering, limits, decoding and mapping stayed the same. Frozen IcyDB `6d421e3` also separates request construction from typed execution in `crates/icydb/src/db/query/typed.rs`. This experiment measures IC DB call sites.

| Eight reachable query shapes | 1 entity, raw bytes | 8 entities | 32 entities | Bytes per added entity, 8–32 |
| --- | ---: | ---: | ---: | ---: |
| Separate fetch in each branch (release control) | 357,892 | 387,483 | 495,949 | 4,519 |
| Shared request initializer | 357,907 | 386,821 | 492,943 | 4,422 |
| Caller fetches once after selecting the shape | 357,780 | 386,286 | 484,005 | 4,072 |

Sharing initialization saved 3,006 bytes at 32 entities but added nine instructions to every warm shape there and 216–224 instructions at one entity. We kept the released initializer. Fetching once saved 11,944 bytes at 32 entities. Seven warm queries used 22 fewer instructions each, while the two-alternative OR filter used 189 more. The full read/replace journey measured 16,534,745 cycles against the control's 16,534,749. This gives applications with conditional listings a useful pattern when the branches return the same type. Separate operations remain valid, and the ordinary growth benchmark continues to exercise separate terminal calls.

Both probes ran all eleven installed variants of `make m2-query-growth`, including result, post-upgrade and replacement checks. The prior release control used the same compiler and workload. To reproduce the caller experiment, apply the [qualification-only patch](https://github.com/dragginzgame/ic-db/blob/2191fc8c7dc35d8f77f49a0cf0f92a8741fed2dd/qualification/experiments/shared-listing-terminal.patch) in a disposable checkout of that revision and run the same target. The 4,072-byte slope belongs to this IC DB growth fixture. The matched legacy workload above has different reachable call sites.

### Entity and named-type growth on 0.27.8

`make m2-named-growth` builds ten release Wasm modules from the same temporary copy of the eight-query-shape host. Each retains the same exports and supports writes, reads, filtered queries and replacement. The PocketIC driver exercised every entity, checked returned rows against tuples, upgraded each canister and repeated reads. Sizes below are uncompressed whole modules. The [artifact receipt](measurements/0.27.8-named-growth.csv) records code-section sizes, digests, cold schema costs and warm query measurements.

| Reachable entity layout | 1 entity | 8 entities | 32 entities | Bytes per added entity, 8–32 |
| --- | ---: | ---: | ---: | ---: |
| Original three Nat64 fields | 359,766 | 388,966 | 497,071 | 4,504 |
| Same layout plus one shared named Nat64 field | 360,125 | 389,854 | 499,637 | 4,574 |

The original marginal cost matches the rounded 0.27.6 result. The second layout includes the additional field, its codec and the fixture’s check of the returned value. Both slopes exceed the roughly 4 KB objective for comparison with legacy; the historical legacy measurement used a different workload.

| Single entity, fourth field is a payload enum | One shared Nat64 newtype | Distinct Nat64 newtype per variant | Difference |
| --- | ---: | ---: | ---: |
| 8 alternatives | 362,160 | 362,439 | +279 bytes |
| 64 alternatives | 370,008 | 374,098 | +4,090 bytes |

At fixed width the same runtime input selects the variant, each payload has the same eight-byte layout, and the query returns the same values. Moving from one to 64 leaf types adds about 65 bytes per extra logical type here. Cold schema construction rose from 279,530 to 910,805 instructions. Subsequent warm filtered query work (mode 10, after opening) also rose from 307,210 to 794,210 instructions. Typed admission currently traverses the proposed entity’s reachable definitions on access. Isolating that traversal would test how much of the warm difference it explains. These synthetic scalar wrappers establish neither arbitrary composite-type costs nor a production latency estimate.

### Typed admission on compiled schema v1

Two PocketIC runs of `make m2-named-growth NAMED_GROWTH_DIR=...` used the same v1 fingerprint grammar and eight query shapes. The control structurally checked the proposed entity on every typed access. The candidate first compared the descriptor address with the immutable descriptor already admitted for that entity. Address equality is sufficient within the running executable. On a miss, structural and transitive checks still apply. Frozen IcyDB also tests object identity for bindings in its store registry (`6d421e3`, `icydb-core/src/db/registry/registry.rs`). This optimization requires no registry or durable identity field.

| Warm filtered query, after opening | Control instructions | Reusing admitted descriptor | Whole-call cycles, control → candidate |
| --- | ---: | ---: | ---: |
| One three-field entity | 184,156 | 178,394 | 7,342,773 → 7,337,011 |
| One 64-alternative enum, shared named payload | 307,450 | 183,504 | 7,466,491 → 7,342,545 |
| One 64-alternative enum, distinct named payloads | 794,210 | 182,744 | 7,965,464 → 7,353,636 |

Both runs verified the returned rows, writes, upgrades and all eight fluent shapes in ten installed variants. In the last row, the reduction was 77.0% of the measured warm query work and 7.7% of whole-call cycles. Cold schema construction still took 910,502 instructions in both builds. Independent descriptor addresses can differ even for equivalent declarations. The fallback accepts reordered equivalent named types and refuses a changed transitive definition. The paired builds isolate admission before the independent removal of pre-cut cursor routing. [Per-variant sizes, hashes and costs](measurements/compiled-schema-v1-admission.csv).

### Cold schema construction on compiled schema v1

The finite-value check propagates required dependencies between records and enums. A scalar wrapper has a primitive or list constructor, and lists, sets and maps can be empty. Those definitions still undergo full structural validation and contribute to the fingerprint. Skipping them in the recursion work queue avoids allocating dependency entries for every named scalar alternative.

Two `make m2-named-growth` runs used the same compiled v1 format, locked release profile, typed-admission fast path and ten installed variants. The table gives the schema acquisition phase on the first query after upgrade, including construction of the retained schema and the clone returned to open.

| Fixture | Before, instructions | After, instructions |
| --- | ---: | ---: |
| 32 entities, primitive fields | 566,407 | 566,407 |
| 1 entity, 8 variants with distinct named scalar payloads | 122,979 | 95,148 |
| 1 entity, 64 variants sharing a named scalar payload | 279,924 | 244,015 |
| 1 entity, 64 variants with distinct named scalar payloads | 910,502 | 506,082 |

In the last case the whole cold call went from 8,471,787 to 8,067,761 cycles. Uncompressed Wasm grew from 374,047 to 374,115 bytes. The result applies to scalar-heavy schemas; deeply recursive record graphs still need dependency propagation. All runs checked rows, writes, filtered queries and upgrades on PocketIC. The artifacts are under `qualification/target/evidence/schema-finite-control` and `schema-finite-final`; select an output location with `NAMED_GROWTH_DIR`.

### Retained schema handles on compiled schema v1

Opening from a retained schema shares its immutable entity roster and named-type graph. Each open still checks the allocation's manifest. Frozen IcyDB used a shared payload for schema snapshots (`6d421e3`, `crates/icydb-core/src/db/schema/snapshot/mod.rs`). Here the payload lives only in memory for the lifetime of the schema handles.

Two matched `make m2-named-growth` runs measured the same warm filtered query (mode 10) across ten installed Wasms. The instruction columns isolate acquiring the schema handle. Cycles include the entire query call.

| Fixture | Acquisition instructions before → after | Whole-call cycles before → after |
| --- | ---: | ---: |
| 1 entity, primitive fields | 619 → 263 | 7,337,006 → 7,336,495 |
| 32 entities sharing named types | 990 → 263 | 7,495,621 → 7,493,286 |
| 1 entity, 64 distinct named scalar payloads | 7,807 → 263 | 7,353,087 → 7,340,372 |

In the last fixture, uncompressed Wasm fell from 374,115 to 372,016 bytes. The whole warm call used 0.17% fewer cycles. The paired artifacts are under `qualification/target/evidence/schema-finite-final` and `schema-metadata-shared`.

### Indexed owner lookup in the 0.27.7 worktree

The secondary-index scan validates the encoded owner ID, builds its lookup key in one allocation and checks the row's identity when validating the index entry. Primary scans still compare the decoded row ID against the physical key. Storage keys and row encoding are unchanged.

Two PocketIC runs of `make m2-aggregate-paths` compared the same 1,536 IC DB queries before and after this change, each with an independently computed result and a frozen IcyDB counterpart. Settled grouped-count handler instructions after upgrade on 511 skewed rows, with the amount threshold set to zero:

| Matching rows | IC DB before | IC DB after | Frozen IcyDB |
| ---: | ---: | ---: | ---: |
| 0 | 862,481 | 861,871 | 2,120,179 |
| 32 | 4,830,602 | 4,820,312 | 5,153,376 |
| 415 | 50,296,356 | 50,124,158 | 32,123,807 |

The dense case saved 0.34%. All 1,536 IC DB cases used fewer instructions, with a median reduction of 0.046%. The benchmark host went from 402,648 to 402,637 uncompressed Wasm bytes. Insert handler totals fell in each of the six measured population intervals. For skewed inserts 129–511 the total went from 572,812,329 to 572,728,386 instructions. Raw results are in `qualification/target/evidence/aggregate-paths-0277-{before,final}/`.

### Query matrix for the 0.27.6 worktree

Measured November 22 on the local query changes after v0.27.5 (base `7028d03`) against frozen IcyDB 0.310.2 (`6d421e3`, SQL disabled). The broad matrix checked 4,680 outcomes against the fixture oracle and verified stable backing after reads. IC DB used fewer handler instructions in 1,666 of 1,908 successful pairs and more in 242. The upper median paired ratio was 0.391. Legacy refused 432 bounded sorts that IC DB answered. The speed comparison excludes those refusals.

The table gives upper median IC DB / IcyDB instruction ratios over balanced and skewed data, settled before and after upgrade. Values below 1 favor IC DB. Instructions include database opening and execution and exclude transport encoding. The [full family matrix](measurements/0.27.6-query-comparison.csv) includes the pair counts, absolute medians and ratio ranges for every family and population across all three runs.

| Query | 32 rows | 128 rows | 511 rows |
| --- | ---: | ---: | ---: |
| Primary-key hit | 0.442 | 0.458 | 0.540 |
| Index prefix, first ten | 0.369 | 0.365 | 0.392 |
| Fluent listing, ascending | 0.291 | 0.346 | 0.370 |
| Fluent listing, compound order | 0.503 | 0.435 | 0.490 |
| Grouped count | 0.328 | 0.527 | 0.937 |
| Grouped sum | 0.352 | 0.515 | 0.635 |
| Whole-entity count | 0.404 | 0.413 | 0.442 |
| Populated prefix, owner-validated count | 0.954 | 2.727 | 11.065 |
| Default prefix count, including misses (separate count host) | 0.451 | 0.567 | 1.155 |
| Indexed existence hit (separate existence host) | 0.476 | 0.492 | 0.629 |
| Indexed existence miss (same host) | 0.412 | 0.421 | 0.552 |

Default `.count()` scans covered index entries while legacy maintains prefix counts on writes. With 511 skewed rows after upgrade, 415 matches took 3,821,886 instructions on IC DB and 1,553,991 on legacy. For 32 matches the costs were 1,047,015 and 1,561,362. With no matches they were 838,923 and 1,559,694. IC DB won all 36 indexed existence pairs. Those use category hits and misses with a 512-candidate allowance. The exact-work-limit changes have separate correctness tests.

The complete broad query hosts measured 402,688 Wasm bytes (374,301 code) for IC DB and 3,295,334 (3,183,403 code) for legacy. Against the [0.26.11 candidate](#filter-costs-before-02611), the current IC DB host grew by 13,002 bytes and used 1.83% more instructions at the median across its 2,340 reads. All 1,908 successful legacy instruction counts repeated exactly. These runs compare whole builds and do not isolate the cost of individual patches.

Reproduce with `make m2-query-matrix`, `make m2-count-paths` and `bash scripts/measure-records.sh exists`. Local evidence is in `qualification/target/evidence/{query-matrix,count-paths,exists}-0276-worktree/`. Each directory contains the per-call CSV, artifact hashes, source diff, lockfile and build receipts. The [fixture definition](#broad-query-matrix-019) describes query parameters, limits and timing boundaries.

### Planner checkpoint after 0.26.9

On 2026-11-21 the unreleased planner and tagged IC DB v0.26.9 each ran the
[broad query matrix](#broad-query-matrix-019) against the same frozen IcyDB
Wasm. Each run checked all 4,680 outcomes against independent expectations and
verified stable backing after each read matrix. Of 2,340 paired reads per run,
432 exercised the documented legacy sort refusal. Across the other 1,908 pairs,
the worktree used fewer instructions than legacy in 1,676 and more in 232.
The median paired IC DB / legacy instruction ratio was 0.384.

| Release-profile query host | Uncompressed Wasm bytes | Code section bytes |
| --- | ---: | ---: |
| IC DB v0.26.9 | 386,117 | 357,964 |
| IC DB planner worktree | 387,058 | 358,951 |
| Frozen IcyDB `6d421e3` | 3,295,334 | 3,183,403 |

Against v0.26.9, the worktree's 2,340 matched IC DB instruction counts ranged
from 0.306% lower to 0.0412% higher, with a median change of −0.045%.
All frozen-engine instruction counts repeated exactly. These cases exercise
existing scalar workloads. The optional, Boolean and enum planner bounds have
separate focused tests. The reported sizes are for the complete hosts.

The broad matrix uses explicit owner validation for category counts. A separate
`make m2-count-paths` run checked 108 successful pairs, including the default
fluent count. After upgrade, the 511-row skewed fixture measured the following
handler instructions, including database open.

| Category matches | IC DB automatic count | IC DB validated count | Frozen IcyDB maintained count |
| ---: | ---: | ---: | ---: |
| 415 | 3,821,466 | 49,035,788 | 1,553,991 |
| 32 | 1,045,446 | 4,699,385 | 1,561,362 |
| 0 | 837,258 | 836,118 | 1,559,694 |

IC DB counts the covered index entries. The default cost grows with the number
of matches. Legacy maintains this prefix count on writes. The separate count
receipts are in `target/evidence/count-paths-0269-planner`.

The raw CSVs, build outputs and logs are under `target/evidence/` in
`query-matrix-0269-planner` and `query-matrix-0269-release` in this workspace.
The control host was built from a Git archive of v0.26.9 with the same locked
release profile, target and `query-matrix` feature, then installed using the
same driver. Run `make m2-query-matrix` to repeat the worktree comparison.

### Broad query matrix (0.19)

`make m2-query-matrix` explicitly builds both existing scalar hosts with fluent,
grouped and count endpoints together. It uses frozen IcyDB
`6d421e3601a3d71e42af23ea5fe6b168cb6ef2ac`, with SQL disabled, and the current IC DB
working tree. No product implementation, frozen source or supplier is modified.
The new host feature explicitly gives IC DB queries a 512-candidate work budget;
its normal 128-candidate default and older comparison builds are unchanged.

Measured 2026-11-16: **4,680 executions** cover 195 cases at each combination of
population (32/128/511), distribution (balanced/skewed), engine and phase (settled
before/after upgrade). Every result agrees with independent source tuples, sorting
and arithmetic; each complete read matrix preserves stable backing. Of 2,340
paired cases, 432 have the expected IcyDB public-lane sort refusal (code 174).
Those are excluded from speed comparisons. Of the remaining **1,908 successful
pairs**, IC DB uses fewer instructions in 1,796 and legacy in 112. These frequencies
reflect the selected matrix, not application query frequencies or independent
random trials.

The schema has three Nat64 fields (`id`, `category`, `amount`) and one
`(category,id)` index. IDs are sequential. Amount is `(id * 37 % 101) * 10`, giving
non-monotonic values and repeated ties. Balanced categories use `id % 4`; skewed
categories use zero when `id % 16 < 13`, otherwise `id % 4`. Thus category zero
contains 415 of the largest skewed fixture's 511 rows. Amount thresholds
0/500/950/1001 exercise dense, selective, sparse and empty results.

The 195 cases comprise four primary hit/miss requests, three first-ten index
listings, four exact counts, 120 fluent listing/sort requests and 64 grouped
count/sum/min/max requests. Fluent limits are 1/8/32; category selections include
0/3/missing 99 and all categories. Ordering is ID ascending/descending, compound
category/ID, or amount descending with ID tie-breaking. This compares first
results, not cursor compatibility. The 511-row ceiling leaves room to establish
scan exhaustion within IC DB's 512-work bound; it does not qualify large retained
jobs, arbitrary datasets, rich types, DISTINCT, averages or projection costs.

The table gives **IC DB / IcyDB instruction ratios**: below 1 is cheaper for IC DB.
Each population's p50 is the upper median of paired ratios across both
distributions, all selected parameters and both phases. The range preserves
the fastest and slowest relative cases instead of hiding them in one average.

| Query family | 32-row p50 | 128-row p50 | 511-row p50 | 511-row range |
| --- | ---: | ---: | ---: | ---: |
| Primary hit | 0.434 | 0.435 | 0.455 | 0.391–0.497 |
| Primary miss | 0.446 | 0.445 | 0.507 | 0.467–0.507 |
| First ten index matches | 0.250 | 0.234 | 0.235 | 0.218–0.264 |
| Empty index listing | 0.260 | 0.258 | 0.314 | 0.308–0.314 |
| Filtered ID ascending | 0.270 | 0.272 | 0.326 | 0.083–0.600 |
| Filtered ID descending | 0.271 | 0.272 | 0.327 | 0.076–0.587 |
| Compound ordered listing | 0.290 | 0.262 | 0.258 | 0.012–0.384 |
| Whole-entity maintained count | 0.394 | 0.390 | 0.392 | 0.348–0.393 |
| Populated prefix count | 0.679 | 1.553 | 5.115 | 1.605–14.441 |
| Empty prefix count | 0.427 | 0.424 | 0.497 | 0.480–0.498 |
| Grouped count | 0.335 | 0.455 | 0.543 | 0.150–2.608 |
| Grouped sum | 0.327 | 0.431 | 0.503 | 0.150–2.571 |
| Grouped minimum | 0.331 | 0.452 | 0.542 | 0.150–2.571 |
| Grouped maximum | 0.331 | 0.451 | 0.541 | 0.150–2.571 |

Two losses deserve separate interpretation:

- Skewed category-zero count at 511 rows costs **22,425,798** IC DB instructions
  versus **1,553,142** legacy instructions before upgrade. IC DB performs an
  indexed, row-validating count; legacy reads synchronized prefix metadata.
  Their exact logical answers agree, but their integrity work and write-side
  obligations differ. The earlier [count profile](#count-cost-decomposition-019)
  identifies owner-row fetch cost; this is not primarily opening overhead.
- Missing-category grouped count at 511 balanced rows costs **5,404,276** versus
  **2,072,550**. IC DB's unordered default uses the primary scan; legacy chooses
  the category index. By contrast, grouping all 511 balanced rows costs 6.97M
  versus 40.61M for count and 7.07M versus 44.30M for sum. These results expose
  access-path/selectivity tradeoffs, not a universal reducer advantage. Explicit
  index selection exists in IC DB but is not substituted for its default in this
  matrix. No planner or counter is added merely to improve these numbers.

Instruction intervals include opening/session construction, admission, query
execution and result conversion, excluding Wire decode/encode. Direct listing
uses IC DB's index-prefix API and legacy's fluent API. Grouped integer sums in
legacy return Decimal and undergo exact in-range conversion in its host. The
group-state ceilings remain different (legacy four groups / 64 KiB, IC DB 32 /
128 KiB); both produce at most four small groups here. Legacy startup and journal
settling happen explicitly after each seed write. Upgrade readiness is measured
separately before either engine's post-upgrade queries; this is not a cold versus
heap-cache benchmark. Query cycles are not inferred from instructions or a
delayed query charge. Startup/reopen call counts, instructions and observed cycle
debits remain in the raw log.

Combined reachable hosts: **321,798 raw / 296,819 code bytes** for IC DB versus
**3,293,215 / 3,181,691** for legacy: 90.2% less raw Wasm in this fixture. This
does not establish complete product parity, entity growth savings or SQL-removal
savings; SQL is already excluded from both builds. Rust 1.100.0 / LLVM 23.1.5,
locked release builds and PocketIC 16.1.0 are used. Artifact SHA-256:

- IC DB: `1ad869f84cd36506fbf1115fc1641c10fb747b3e74c1f4510bd926879d93bbed`.
- IcyDB: `3056bfc82d31d63572328480e1071c95e4eb7c30742a74bd49387b006bc8eb43`.

Evidence is in `target/evidence/query-matrix/`: `queries.csv` contains every
measurement/refusal; `summary.tsv` contains family p50/ranges; `results.log`
contains readiness costs and exact-result checks. Source HEAD/diff/hashes, the
driver, lock, feature graphs, compiler/build receipts and both artifacts identify
the run. The qualified lock SHA-256 is
`0344fcaf2a4482df6935a9e70a146622095086f329ca594f6bb070ffcd078f1a`.

### Automatic index selection in the mounted listing (0.28.0)

Two `make m4-lifecycle` runs compared the explicit `parent,id` index prefix on tag `v0.28.0` with a fluent parent equality, the same residual minimum score and the same requested order. The mounted handler passes its decoded cursor to `.after_optional()`. The driver compares every returned ID with its independent map and requires the total examined to equal the size of the selected parent's range. The seed has 128 items. One write moves an item from the smaller parent to the larger parent.

| Parent and phase | Candidates | Matches | Calls at work limit 8 | Explicit handler instructions | Automatic handler instructions |
| --- | ---: | ---: | ---: | ---: | ---: |
| Large, seeded | 112 | 9 | 15 | 18,864,434 | 19,259,049 |
| Large, after move | 113 | 10 | 15 | 18,992,636 | 19,387,261 |
| Large, after upgrade | 113 | 10 | 15 | 23,414,352 | 23,777,995 |
| Small, seeded | 16 | 2 | 3 | Unmeasured | 3,189,538 |
| Small, after move | 15 | 2 | 2 | Unmeasured | 2,594,694 |

The automatic listing examined the same candidates on the large parent and cost 2.1% more handler instructions in the seeded case. This measures the complete handler, including query admission and execution. Frozen IcyDB `6d421e3` also proves ordering after equality-bound index components in `db/query/plan/order_contract/mod.rs`. Both runs passed all three installed lifecycle tests.

### ID projection in the mounted listing (0.28.0)

The same unhinted listing previously fetched entities and collected their IDs. It now calls `.select(|r| r.id)` on both sides of the score-widening migration and sends the resulting IDs in the same reply. The score predicate still needs the owner row. All 16 observations across the two parent sizes, work limits and lifecycle phases matched on page count, candidates, results and empty continued pages. Both installed hosts passed the independent model checks.

| Work limit 8 | Entity fetch, handler instructions | ID projection, handler instructions |
| --- | ---: | ---: |
| Large parent, seeded | 19,259,049 | 19,273,704 |
| Small parent, seeded | 3,189,538 | 3,192,540 |
| Large parent, immediately after upgrade | 23,777,995 | 23,807,665 |

The large seeded listing used 0.08% more handler instructions. Uncompressed mixed-host Wasm grew from 1,329,801 to 1,331,382 bytes. The host already uses full-entity reads for its snapshot endpoint. This fixture retains projection to exercise the public scalar result across the migration. The [isolated column listing](#typed-column-listing-on-pocketic-0273) measures projection with larger rows and reports database output bytes separately.

### Installed multi-entity host footprint (0.29.1 worktree)

Two builds of the records qualification canister used the same locked release profile and seeded records schema. The second enabled `mixed-lifecycle`, adding Canic’s database mount, the parent/item/link workload, retained counts, schema-copy support and their Wire handlers. Each Wasm was installed on a fresh PocketIC instance and upgraded to the same executable. The complete stable backing survived upgrade byte for byte on each instance, and both returned the three expected indexed records afterward.

| Host | Raw Wasm bytes | Code-section bytes | Query/update exports | Seeded stable bytes | Install cycles | Stop/upgrade/start cycles |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Records | 1,221,720 | 1,162,309 | 109 | 262,144 | 6,504,562,533 | 2,513,372,480 |
| Records plus mounted workload | 1,349,361 | 1,286,154 | 113 | 393,216 | 7,176,021,107 | 2,772,793,160 |

The mounted workload added 127,641 uncompressed Wasm bytes (10.4%) in this already populated fixture. This delta includes its application and maintenance code together with Canic. Neither binary represents a production application. Seeded stable bytes are physical backing length; install and upgrade cycles are whole-operation canister balance deltas. A ten-minute simulated cooldown between the two operations replenished the install-code allowance and is excluded from the upgrade delta.

A second build series isolated the entry points in a disposable source copy with Rust 1.100.0, the same lockfile and the same fat-LTO release profile. The rows are cumulative. Each increment includes the newly reachable handler, transport and shared routines first used at that step. Attribution depends on the order.

| Newly reachable in the records host | Raw Wasm bytes | Added bytes | Code-section bytes | Query/update exports |
| --- | ---: | ---: | ---: | ---: |
| Records baseline | 1,221,800 | — | 1,162,309 | 109 |
| Mixed store, schema and retained-job initialization | 1,224,216 | 2,416 | 1,163,522 | 109 |
| Mounted inspection | 1,229,144 | 4,928 | 1,168,069 | 110 |
| Mounted snapshot and paged queries | 1,259,995 | 30,851 | 1,198,296 | 111 |
| Mounted batches, managed replacements and retained counts | 1,323,979 | 63,984 | 1,261,134 | 112 |
| Migration, validation, publication and cleanup | 1,349,441 | 25,462 | 1,286,154 | 113 |

A separate compile-only control kept all 112 exports and the same request and reply types, then replaced the retained-count dispatch arm with a refusal trap. The artifact fell from 1,323,979 to 1,282,065 bytes. Restoring that arm made 41,914 bytes reachable, about two-thirds of the write increment. It exercises starting and resuming scalar and grouped jobs, expiry and cancellation across the source and target row types. This measures the complete handler and everything the linker can drop with it. It does not separate per-entity duplication from shared job machinery.

Holding the mounted protocol and job lifecycle fixed, a second experiment enabled the same scalar and grouped count operations on one more Rust entity type. The one-type controls returned `Error::InvalidTransition` on the second selector. Both retained the original filtered count on `Item`, cleanup and cancellation. All five Wasm modules validated with identical sets of 112 query/update exports. The binaries were compared at compile time. [Sizes and artifact hashes](measurements/0.29.1-retained-count-growth.tsv)

| Second count target | One type, raw bytes | Two types, raw bytes | Added raw bytes | Added code bytes |
| --- | ---: | ---: | ---: | ---: |
| Migration target (same logical `Item`, wider score) | 1,316,657 | 1,323,979 | 7,322 | 7,298 |
| Separately named `OtherItem` in the same store, identical fields and indexes | 1,316,728 | 1,324,097 | 7,369 | 7,347 |

For the migration pair, vary only the `TargetItem` arm of `CountRequest::Run`. The two-type build reproduced the original mounted write artifact byte for byte. For the same-store pair, declare `OtherItem` alongside `Item` in both builds, always open the source store for that request, and vary only the second arm between refusal and `run_count(db.query::<OtherItem>(), …)`. Both use the same `ParentKey` group projection. Almost the entire increment is executable code. It includes specialization of the fixture's generic dispatch as well as reachable engine code. Two types establish a marginal cost at this composition, not a many-entity growth rate.

The copied baseline and full build each differed from the installed artifacts by 80 bytes outside the code section. Their raw delta reproduced the installed 127,641 bytes exactly. To reconstruct the intermediate builds, enable `mixed-lifecycle`, retain initialization, omit the standalone `mixed_migrate` entry point and add the pinned Canic 0.264.0 mount's original `@method` invocations in inspection, query, write order. Restore the unmodified fixture for the full build. Each intermediate artifact retained every baseline query/update export. Only the two original complete hosts were exercised on PocketIC.

The same records endpoint then moved entry 1 from category 1 to 0 and changed its amount from 11 to 12. The first update followed upgrade and a query. A second update restored the row, and the third replayed the original move against the warm host. After every update the driver checked both complete category listings. The amounts below are canister balance deltas around each update, excluding the verification queries. Two runs on fresh instances reproduced all six charges exactly.

| Indexed replacement | Records cycles | Records plus mounted workload cycles | Increase |
| --- | ---: | ---: | ---: |
| First update after upgrade | 9,168,069 | 9,389,874 | 2.42% |
| Warm update, same move | 7,957,387 | 8,100,122 | 1.79% |

These measurements cover the shared records endpoint while the extra workload is idle. Requests sent through the Canic mount have their own application costs.

Reproduce from the repository root:

```sh
make m1-records-artifact
make m4-lifecycle
IC_DB_M1_RECORDS_WASM="$PWD/qualification/target/evidence/m1/records.wasm" \
IC_DB_M4_WASM="$PWD/qualification/target/evidence/mixed-lifecycle/host.wasm" \
bash scripts/with-pocketic.sh cargo test --locked --manifest-path qualification/Cargo.toml \
  -p ic-db-m0-rollback-driver --test mixed_lifecycle compare_records_host_composition -- --exact --ignored --nocapture
```

#### Sharing aggregate admission across entities

Before the change, the same-store symbol builds showed separate `Query<OtherItem>::aggregate_plan` and `retained_groups` bodies (676 and 673 bytes respectively). Enabling names changed each code section by 558 bytes and preserved the 7,347-byte code delta. Fat LTO also redistributed code between the mounted update dispatcher and its handlers, so adding the largest symbol differences would overstate the opportunity. The product change passes the resolved entity descriptor into shared request planning, group selection and retained-group construction. The typed fluent methods still select the entity. All size decisions below use the stripped release builds.

| Stripped workload | Before, bytes | After, bytes | Bytes saved |
| --- | ---: | ---: | ---: |
| Retained counts on one entity | 1,316,728 | 1,311,996 | 4,732 |
| Same retained counts on two entities | 1,324,097 | 1,317,980 | 6,117 |
| Increment for the second entity | 7,369 | 5,984 | 1,385 |
| Complete installed records host | 1,221,720 | 1,218,605 | 3,115 |
| Complete installed mixed host | 1,349,361 | 1,343,842 | 5,519 |

The two-type build retains 112 query/update exports. The remaining 5,984-byte increment includes typed dispatch and engine operations. Its owner-level breakdown is still open. [Matched build hashes](measurements/0.29.1-retained-count-growth.tsv)

The installed mixed-history suite passed across writes, grouping, retained-job retries, invalidation, upgrade and schema copy. The quiet grouped count fell from 5,238,431 to 5,238,341 handler instructions. The dense filtered count rose from 11,870,740 to 11,870,795 instructions over four advances. Indexed replacement cycle charges matched the earlier table on both hosts. Physical seeded backing and query/update export counts matched as well.

### Mounted indexed updates by batch size

On the 0.29.1 worktree, `make m4-lifecycle` installed the same Canic host on three fresh PocketIC instances. Each started with the same 12 items across four parents. The workload read and updated every item's score, reversing their score order. Only the number of changes sent in each update varied.

| Rows per update | Update calls | Total handler instructions | Peak handler instructions per call | Total cycles charged |
| ---: | ---: | ---: | ---: | ---: |
| 1 | 12 | 16,400,936 | 1,486,650 | 100,579,241 |
| 4 | 3 | 12,163,442 | 4,210,453 | 33,318,612 |
| 12 | 1 | 10,281,361 | 10,281,361 | 17,427,365 |

Cycles are the canister balance delta across the measured update calls. Installation, seeding and verification are outside that interval. After each run, snapshots for all four parents matched the independent model, including the indexed order and entity revisions. The item revision advanced once per committed batch.

For these rows, one batch used 37% fewer handler instructions and 83% fewer cycles than twelve calls. Its peak handler work was 6.9 times higher. A second pass gave the last item a reference to a missing parent. With batches of 1, 4 and 12, respectively, 11, 8 and 0 of the second pass’s changes survived. In each case the refused update left stable memory byte-for-byte identical to its state immediately before that call. Retrying just that batch with a valid final command completed the pass. Snapshots after refusal and retry checked the rows, both index orders and entity revisions against the independent model.

### Returning one managed row from a mounted batch

On the 0.28.2 worktree, `make m4-lifecycle` installed the same Wasm on two fresh PocketIC instances. Each Canic update opened the records store, read two managed rows, queued both replacements and returned the first row. One path used `commit` followed by `get` within the update. The other used `commit_returning`. Both returned the same Wire shape.

| Mounted update | Commit + get instructions | Returning instructions | Commit + get cycles | Returning cycles |
|---|---:|---:|---:|---:|
| Change both rows | 3,137,593 | 3,063,658 | 10,164,040 | 10,090,247 |
| Repeat unchanged at a later time | 701,435 | 628,464 | 7,727,642 | 7,654,723 |
| Refuse a duplicate unique value | 874,814 | 873,439 | 7,888,925 | 7,887,508 |

Instructions cover the application handler. Cycles are whole-update balance deltas. On the changed batch, returning the prepared row saved 73,935 instructions (2.4%) and 73,793 cycles (0.7%). Both paths already finished in one update call.

An independent query checked both rows, their creation and update times, the timestamp index and the entity revision. Both paths produced identical stable bytes. The unchanged replay preserved the original update time, and both replay and refusal preserved the full backing. This measures two small rows of one entity on the qualification host. The Toko registry uses a different schema.

### Managed upsert across an installed upgrade

Using IC DB 0.30.1, the Canic-mounted update upserted a missing row, then used a single batch to update that row and create a receipt. Both requests supplied epoch timestamps. The first reply carried the insertion time; the second returned the persisted row with its original creation time and the batch update time.

After advancing the clock ten minutes and upgrading to the same Wasm, the driver replayed the batch and received the same row with the same times. A subsequent batch assigning the same unique body to both rows returned the unique constraint error. The driver compared the complete stable backing against the pre-upgrade snapshot after each call. An independent query confirmed both stored rows, an empty index range at the original update time, both IDs at the new update time and an entity revision of two. Reproduce with `make m4-lifecycle`.

### Mounted grouped count under interleaved writes

On the 0.28.2 worktree, `make m4-lifecycle` counted 12 items by parent using the Canic update mount and three candidates per advance. Initially each of the four parents owned three items. The driver kept an independent map of items and checked every completed group. It cancelled each handle before explicitly starting the next attempt.

| Write schedule during the job | Advances | Examined | Outcome | Handler instructions | Update cycles |
| --- | ---: | ---: | --- | ---: | ---: |
| Quiet | 5 | 12 | Complete | 5,522,445 | 47,918,405 |
| Change a parent’s code before each of advances 2–5 | 5 | 12 | Complete, same groups | 5,522,965 | 47,920,012 |
| Move an item after one advance | 2 | 3 | Invalidated | 2,588,380 | 23,752,049 |
| Move it after three advances | 4 | 9 | Invalidated | 4,466,046 | 39,781,709 |
| Move it after four advances | 5 | 12 | Invalidated | 5,391,313 | 47,782,174 |
| Explicit retry after writes stop | 5 | 12 | Complete, updated groups | 5,477,350 | 47,872,796 |

Totals include starting the job and all advances through the reported outcome. Cycles are the corresponding PocketIC balance deltas. Interleaved writes and handle cleanup are excluded. Explicit cleanup took one additional update costing 7.33M cycles per handle.

Four full chunks consumed the 12 rows. The fifth advance established exhaustion. A source change before that call invalidated the whole result, even after all 12 candidates had been examined. In all three interrupted attempts, the first advance after the move returned invalidation with the previous examined count and no groups. The quiet retry returned counts of 3, 2, 3 and 4 in parent order. A write to the referenced parent entity could proceed between every pair of advances because the job groups the parent keys stored on items.

For this fixture, the required quiet interval spans job creation through the fifth advance. Its elapsed duration depends on how the caller schedules those messages. The run measures the cost of explicit retry under fixed interleavings and does not estimate production write rates.

**Retrying after a missing reply.** The same mounted driver discarded the responses to advances 0 and 1, upgraded the canister and retried sequence 0 with the original handle. It received the latest checkpoint at sequence 2 with six candidates examined. A request for sequence 3 returned `InvalidJob` and preserved the full stable backing. Resuming from sequence 2 then finished with twelve examined candidates.

The driver also discarded the completion reply, started a second job and moved an item after the second job’s first advance. Retrying the completed job returned the original four group counts, which the driver checked against its pre-write model. Retrying the unfinished job’s stale sequence returned `Invalidated` with three candidates examined. The driver simulated missing replies by ignoring successful responses. This qualifies recovery when the job handle is known and still retained. Frozen IcyDB `6d421e3` stored a last advance receipt in `icydb-core/src/db/resumable_job/mod.rs`. IC DB recovers these outcomes from its existing checkpoint.

**When a completed reply expires.** The same handle returned its saved groups one millisecond before the fixture’s one-hour deadline. At the deadline, retrying the same sequence returned `Expired` with all 12 candidates already examined. Fifteen new jobs then filled the remaining slots. Starting another returned `JobCapacity` until the driver cancelled the expired handle. With only that slot free, the next job necessarily reused it. Delayed resume and cancellation requests from the previous handle both returned `InvalidJob` and preserved the complete stable backing. The replacement then advanced three candidates from sequence zero. This checks slot reuse through the mounted API while treating handle bytes as opaque.

**Cleaning a full store while a count runs.** Five of the 16 jobs reached their deadline one minute before the other eleven. With a removal limit of two, consecutive mounted cleanup calls removed 2, 2 and 1 jobs. These calls cost 8,034,542, 8,068,821 and 7,819,389 cycles respectively, including the Canic update. Between calls the surviving grouped count advanced three items at a time, then completed with all four counts matching the independent model. A fourth cleanup removed zero. That call and attempts to resume the five removed handles preserved the entire stable backing. These are small job frames. The [near-limit cleanup comparison](#near-limit-job-cleanup-on-storage-0788) measures larger records on the same supplier through the standalone qualification host.

On the 0.29.1 worktree, two new jobs took both freed slots immediately after the first cleanup. The driver upgraded the mounted canister, then issued the same cleanup request twice. Those calls removed the remaining two and one expired jobs respectively. The original live count finished with the model’s group counts, both new handles advanced from sequence zero, and all five expired handles refused. Retrying cleanup performs another bounded sweep of the current store, so a caller that misses a reply can continue until a sweep returns zero. Each removal count belongs to that call.

### Live listing after the cursor row is deleted

On the 0.29.0 engine, `make m4-lifecycle` used the existing 128-item Canic fixture to resume a filtered listing across an atomic write. The first page examined eight candidates for parent 1, ending at ID 9 with no matches. A control read from that continuation returned ID 10. One batch then deleted ID 9, moved ID 10 to another parent, made IDs 3 and 12 qualify, and appended qualifying ID 130.

Resuming the original token returned IDs 12 and 130 and skipped ID 3, which had already been passed. Across 14 subsequent pages the driver examined 105 candidates, returned 11 matches and observed three empty continued pages. Both the ordered IDs and examined count matched the independent model restricted to the current parent range after ID 9. The resumed calls used 19,397,389 handler instructions in total, peaking at 1,559,308 in one call. This qualifies live enumeration with an immutable ID tie-breaker and changing filter membership.

**Changing the sort key between pages.** The same fixture uses its existing `(score, id)` index to list four qualifying items with tied scores. Page one returns IDs 132 and 133 at score 100. A control read from that cursor returns 131 and 134. A single batch raises 132’s score to 101 and lowers 131’s to 100. All four items still qualify. Resuming the original cursor now returns 132 and 134, matching the independent model sorted strictly after `(100, 133)`. ID 132 appears twice across pages, while ID 131 moves behind the boundary before the caller sees it. Callers that require every identity exactly once need a stronger enumeration contract.

### Retained count update budgets in the mounted host (0.28.0)

`make m4-lifecycle` starts two exact item counts on the same warm 128-row database. The source revision stays fixed. The driver checks the answer against its map and checks the advance count against the requested budget, allowing a final call to observe exhaustion. Each job is cancelled after measurement.

| Candidates per advance | Updates to finish | Total handler instructions | Peak handler instructions per update | Canister balance debited across advances |
| ---: | ---: | ---: | ---: | ---: |
| 2 | 65 | 62,785,073 | 1,038,382 | 522,690,769 cycles |
| 16 | 9 | 10,019,820 | 1,221,664 | 73,699,756 cycles |

The larger budget reduced cycle debit by 85.9% and raised the peak handler instructions by 17.7%. Both measurements exclude starting and cancelling the job.

The mounted workload also starts two jobs at the same item revision and gives each nine advances before a single committed update moves an item to another parent. At two candidates per call the job is still running and its next advance reports invalidation, even though the move preserves total cardinality. At 16 candidates per call the ninth advance finishes at 128. Replaying that ninth request after the move returns the same result and checkpoint sequence. Both jobs can then be cancelled. This fixed schedule tests the effect of available update calls; completion under application traffic depends on how many advances the caller can make between source writes.

#### Retained count at the default query work budget (0.29.1 worktree)

The same installed 128-item workload compared three explicit advance budgets on an unchanged source revision. Each job returned 128 and was then cancelled. Cycle totals cover only advances. A final update observes exhaustion when the last chunk exactly fills its budget.

| Candidates per advance | Updates | Total handler instructions | Peak handler instructions | Total cycles |
| ---: | ---: | ---: | ---: | ---: |
| 2 | 65 | 59,981,200 | 996,192 | 519,873,296 |
| 16 | 9 | 9,627,395 | 1,174,799 | 73,305,578 |
| 128 | 2 | 3,367,269 | 2,392,135 | 17,522,822 |

Using the existing default-sized budget of 128 cut advance cycles by 76% relative to 16, with approximately twice the peak instructions. This qualifies the throughput tradeoff for this scalar count and row shape.

#### Completing a full final retained chunk (0.29.1 worktree)

At a retained work or input-byte boundary, the scan now checks the existing range iterator for one more lazy entry. It leaves that entry's row and index owner unread. The saved cursor still points after the last processed candidate. The probe adds bounded traversal work on intermediate chunks and can remove a whole update at exhaustion. Ordinary list pages use their existing continuation rules.

| Work per advance | Updates before → after | Advance cycles before → after | Peak handler instructions before → after |
| ---: | ---: | ---: | ---: |
| 2 | 65 → 64 | 519,873,296 → 512,527,509 | 996,192 → 1,039,340 |
| 16 | 9 → 8 | 73,305,578 → 65,330,517 | 1,174,799 → 1,176,148 |
| 128 | 2 → 1 | 17,522,822 → 9,469,294 | 2,392,135 → 2,391,094 |

All runs returned exactly 128. Cycle totals cover advances only. The unchanged 12-row grouped workload at work 3 finished in four advances and preserved its completed result on retry after a source mutation. The complete mixed host grew by 62 raw Wasm bytes.

### Skewed application workload (0.23.10)

`make m4-lifecycle` runs the existing Canic-mounted application on two parents,
128 items and 16 links. Initially 112 items share one parent. The listing scans
that parent's index in ID order with a residual minimum score of 10 and a
two-row output limit. In each phase, three independent listings start at the
beginning with work budgets of 1, 8 and 32 candidates. The application defaults
to eight when the caller omits the budget. The qualification checks that a
sparse page actually examines eight candidates and compares every returned ID
with the independent map. The table records the original explicit-budget run.
Totals include the final page.

| Listing phase | Work per call | Calls | Candidates | Matches | Empty continued pages | Total handler instructions | Peak per call |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Seeded | 1 | 113 | 112 | 9 | 103 | 62,001,039 | 637,262 |
| Seeded | 8 | 15 | 112 | 9 | 5 | 18,423,660 | 1,380,052 |
| Seeded | 32 | 5 | 112 | 9 | 0 | 13,989,303 | 3,482,578 |
| After write | 1 | 114 | 113 | 10 | 103 | 62,679,266 | 644,716 |
| After write | 8 | 15 | 113 | 10 | 5 | 18,550,901 | 1,380,052 |
| After write | 32 | 6 | 113 | 10 | 0 | 14,632,942 | 3,482,578 |
| After upgrade, before an update | 1 | 114 | 113 | 10 | 103 | 96,276,771 | 940,525 |
| After upgrade, before an update | 8 | 15 | 113 | 10 | 5 | 22,983,435 | 1,674,329 |
| After upgrade, before an update | 32 | 6 | 113 | 10 | 0 | 16,405,118 | 3,781,481 |
| After first post-upgrade update | 1 | 114 | 113 | 10 | 103 | 62,322,808 | 643,285 |
| After first post-upgrade update | 8 | 15 | 113 | 10 | 5 | 18,510,147 | 1,377,489 |
| After first post-upgrade update | 32 | 6 | 113 | 10 | 0 | 14,607,176 | 3,483,066 |

The move used 2,097,792 handler instructions and reduced the canister balance
by 9,113,932 cycles. A count already in progress reported invalidation on its
next advance (837,301 instructions). Its replacement processed two candidates
per advance and survived the upgrade. It returned exactly 128 after 65 advances
and 62,630,893 handler instructions summed across those advances, excluding
start and cancellation. No further item edits occurred during the replacement.

At budget 32, the post-write listing took six calls and each examined candidate
was counted once across the listing. Before the first post-upgrade update,
the six calls cost 16.41M instructions in total, versus 96.28M at budget 1.
The peak per call rose from 0.94M to 3.78M instructions. Budget 8 reached
22.98M total with a 1.67M peak. The absolute post-upgrade premium over the
post-write listing fell from 33.60M instructions at budget 1 to 1.77M at
budget 32, about 0.295M extra per query at either budget. After a successful
count advance, listings returned to their earlier cost range. This PocketIC sample uses the qualification
mount and measures instructions inside handlers. The retained run log is
`qualification/target/evidence/mixed-lifecycle/run.log`.

### Mixed workload rerun (0.23.21 development)

On November 19, `make m4-lifecycle` passed against `c5a8fc3` plus the
unreleased DISTINCT changes with Storage 0.78.7. The mixed host Wasm SHA-256
was `d3f3e8273c118c7c0087a021e9cbd1ec8dcca091467c044592bed2c30390a5b6`.
The independent model checked 616 complete read observations, including
grouped counts, over the write, upgrade and migration history.

| Operation | Observed result | Handler instructions |
| --- | --- | ---: |
| Seeded indexed listing, eight candidates per call | 112 examined, nine matches, 15 calls, five empty pages with continuation | 18,489,254 total |
| Source read-modify-replace, 13 samples | 8,206,365–8,562,925 cycles debited per update | 1,192,289–1,548,849 per update |
| Move item during an unfinished count | Next advance reported invalidation | 2,101,295 for the move, 838,918 for the advance |
| Fresh count across upgrade | 128 items in 65 advances | 62,718,929 across advances |

The separate `make m2-contention` run covered grouped jobs. An input write
invalidated unfinished groups for that entity. A completed grouped sum retained
its answer through the write and upgrade. In the 96-row scalar sum fixture,
the four fixed write schedules allowed zero completions at 12 candidates per
advance and two at 48. These schedules exercise the tradeoff between work per
message and opportunities for invalidation. They do not estimate a production
completion rate. Neither workload measures a DISTINCT speedup.

### Compound equality lookup (0.23.12)

The opt-in native test compares IC DB with frozen IcyDB at `6d421e3`.
A route has a unique key on two principals. Each principal also occurs in
another route. Both engines receive equality filters in both orders and must
return the expected ID or a miss under default and descending ID order,
including when a further ID filter accepts
or rejects the owner. IcyDB uses its typed query builder in
`crates/icydb/src/db/query/typed.rs` with `.limit(1).execute_live_page(None)`.
IC DB checks both `.first()` and an ID-only projection with a one-candidate
work limit. This measures result agreement. IC instruction costs remain unmeasured.

The 0.23.21 development run also fixes only the issuer and projects DISTINCT
subjects in subject order. The two-match, one-match and missing issuers exercise
continuation and exhaustion on the same records. Legacy's public typed page
returns whole routes. The comparison reads their subjects directly because
the declared unique pair already guarantees one occurrence per issuer.
For issuer 1 the two orders deliberately disagree. Subject order returns
subjects 2 then 3 on both engines. In ascending ID order IC DB returns subject
3 from ID 3, advances past another issuer at ID 6 with an empty continued page,
then returns subject 2 from ID 9. The same test checks that legacy refuses
that order with `QUERY_READ_SORT_REQUIRES_MATERIALIZATION` (174).
Frozen IcyDB tests adjacent and replay-based projected DISTINCT internally in
`crates/icydb-core/src/db/session/write/mixed_relation_batch_tests/mod.rs`
using `distinct_for_internal_execution()`. That internal entry point is outside
the SQL-disabled public typed benchmark.

```sh
cargo test --locked --manifest-path qualification/Cargo.toml -p ic-db-sqlite-reference --test scalar_matrix compound_equality_lookup
```

### Automatic equality listings (0.23.13)

On the 128-row fixture below, the automatic IC DB query declares category equality
and the amount threshold. Its default order is ascending ID. The control on the
same Wasm supplies the category through `using_index("category,id", ...)`.
Frozen IcyDB `6d421e3` uses fluent filters and requests ascending ID explicitly.
The two IC DB routes include their respective predicate and validation costs.

| Category | Qualifying / category rows | Calls through exhaustion | IC DB automatic | IC DB explicit | IcyDB |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1 | 10 / 113 | 6 | 14,577,642 | 14,407,193 | 30,175,770 |
| 2 | 2 / 15 | 2 | 2,557,372 | 2,521,915 | 5,693,865 |

Values are total handler instructions after upgrade and readiness. Each call
opens the database and returns up to two full rows. Both traversals include
the final empty call. The driver checks each tuple against its independent
oracle and verifies stable memory before and after each traversal. These
measurements use caller-supplied last-ID boundaries. Engine cursor resumption
is covered separately by the query suite. The automatic IC DB totals were
1.18% and 1.41% above the corresponding explicit totals.
[Seeded and post-upgrade page costs](measurements/0.23.13-keyset-listing.csv)

The original `make m2-keyset-comparison` retained artifacts and
source inputs in `qualification/target/evidence/keyset-comparison-02313/`.
Wasm SHA-256 was `a49b7b563df61d5950132d409b19648166d0140795cb15b6ca9b28a94748890e`
for IC DB and `08ce7449d2a9110b0a087afb328e68d94de7da3429856427e092e48bf6541dfa`
for frozen IcyDB's comparison host.

### Matched complete keyset listing (0.23.10)

`make m2-keyset-comparison` seeds both scalar Wasm hosts with the 128 item
tuples from the [skewed application](#skewed-application-workload-02310)
after item 128 moved. Both use the public fluent interface to select category
1 and amount at least 10 in ascending ID order. Each call asks for two full
rows. Following a full page, the caller adds `id > last_id`. Five pages each
return two tuples and a sixth returns empty. Every tuple and its position
agrees with an independent oracle, and the driver checks stable memory before
and after both traversals.

| PocketIC handler instructions | IC DB | Frozen IcyDB `6d421e3` |
| --- | ---: | ---: |
| Complete listing after seeding | 14,574,185 | 30,355,082 |
| Explicit readiness after upgrade | 438,073 (1 update) | 5,844,846 (2 updates) |
| Complete listing after upgrade and readiness | 14,574,182 | 30,175,705 |
| Most expensive page after readiness | 3,537,019 | 6,710,107 |

Frozen IcyDB's typed scalar limit applies across a cursor traversal. Starting
each request at the next ID gives both hosts the same output contract on fixed
input. IC DB allows up to 512 candidates in each request. Legacy uses public
read admission. The original Canic listing permits eight candidates, can return
empty continued pages, and measures the full application handler. This scalar
comparison measures query construction, execution and tuple conversion inside
each host, excluding transport. Each page uses the last emitted ID as its
boundary. Native cursor formats are outside this comparison. The isolated runner retains the feature graphs, Wasm
artifacts, source digests and individual page costs in
`qualification/target/evidence/keyset-comparison/`.

#### Membership changes between pages

The same runner takes a first page ending at ID 21, then moves IDs 8 and 32
into the matching category and ID 43 out of it using three read-modify-write
calls. After an unchanged executable upgrade and readiness, the caller
continues from ID 21. Both engines return the new match at 32 and omit 43.
ID 8 appears only when the caller starts again. The original traversal yields
ten rows and the fresh traversal yields eleven. Both sequences are checked
against independently maintained tuples on immutable primary-key ordering.

| Stage, handler instructions | IC DB | Frozen IcyDB |
| --- | ---: | ---: |
| First page before edits | 2,366,289 | 6,710,107 |
| Three read-modify-write calls | 4,511,383 | 8,955,810 |
| Explicit post-write settling in this harness | 0 | 12,794,476 |
| Readiness after upgrade | 435,851 | 5,844,846 |
| Remaining pages through exhaustion | 11,972,507 | 23,446,337 |
| Sum through exhaustion | 19,286,030 | 57,751,576 |
| Separate fresh traversal after edits | 14,415,124 | 32,477,547 |

The totals sum instrumented handler work. They exclude executable installation,
upgrade execution, transport and the independent fresh read. The legacy harness
drives startup after each write. The settling figure is the cost of that
schedule, and does not establish the minimum cost for a different schedule.

### Opening costs through the Canic mount (0.23.7)

The historical run used
Canic 0.223.1 at `bbc13c36afc88f8dcd09072c1cbfd4478943fffd` and workspace
IC DB. The signed-HTTP producer used its own locked dependencies. Both paths then used Wire 0.25.0. Current runs select the released Canic dependency in the qualification manifest.

The database contains four parents, twelve items and twelve links. The indexed
query returns the same item and cursor after examining one candidate. The batch
replaces an item with its existing values. All calls together preserve the
complete stable backing. Each row is one PocketIC observation.

| Application call | After seeding | First call of its kind after upgrade | After the first update |
| --- | ---: | ---: | ---: |
| Indexed page, handler instructions | 469,812 | 759,195 | 465,649 |
| Identical replacement, handler instructions | 425,347 | 717,369 | 423,709 |
| Identical replacement, canister balance decrease in cycles | 7,439,318 | 7,731,959 | 7,437,715 |

A second query before any update also used 759,195 instructions. Both queries
initialized the heap for their own execution. The first successful update
retained the initialized host for later calls. Handler instructions include
opening and database work. They exclude Canic guard and frame processing.
The balance deltas measure complete update calls and can include periodic charges.
These results cover reopening a populated database after upgrade.

The retained-count comparison uses two installations seeded by the same batches.
Both start a count and process two items. One installation then upgrades with
the same Wasm. At the same simulated time, both receive the same handle and
sequence 1 with a two-candidate budget. The driver checks byte-identical stable
memory in the two installations both before and after this measured advance.
Both return sequence 2, still running, and complete with 12 items at sequence 7.

| Retained-count advance | Warm installation | First update after upgrade | Increase |
| --- | ---: | ---: | ---: |
| Handler instructions | 890,112 | 1,020,156 | 130,044 (14.6%) |
| Canister balance decrease in cycles | 7,962,317 | 8,092,571 | 130,254 (1.6%) |

The cycle sample starts after the upgrade and a simulator tick. It covers the
complete update, including transport. The instruction counter covers the
handler, including opening the database and job store and saving progress.
These totals establish the first-advance premium for this fixture. They do
not isolate the cost of either store.

### Mixed-history qualification (0.19)

Run `make m4-lifecycle` after the existing `make m0-setup`. This selects only the
`mixed-lifecycle` host feature and the mixed-history and paired-count driver tests; it does not run the full
qualification suite or expose fault controls in ordinary builds. Product crates,
formats and public APIs are unchanged. The model uses ordinary `BTreeMap`s and
full-state uniqueness/reference checks, without an IC DB dependency, codecs,
schema metadata or product query helpers.

The three synthetic entities are parents with unique codes, items with indexed
scores and references to parents, and links referencing items. Twelve fixed
rounds change keys, values and batch order. Initial population is 28 records,
peak population 31; the largest batch has 24 commands. Queries return complete
results within 32 rows, retained jobs advance two candidates per call, and copy
uses two rows / 4,096 encoded bytes per chunk. These names are fixture data, not
a proposed application schema or public request protocol.

The 2026-11-16 run passes:

- 153 attempted batches, including three-record chain insertion/deletion,
  read/modify/replace, reference repointing and unique-value swaps. Every attempt
  is followed by four complete observations compared with independently expected
  rows, counts, revisions, parent-prefix filtering, score-index order and grouping.
- 73 refused batches and 13 no-ops preserve the complete stable backing. Missing
  targets, duplicate commands, unique collisions and surviving references refuse
  without applying an earlier valid command in the same batch.
- An incomplete exact count survives unrelated writes, no-ops, a refused write
  and upgrade, then explicitly invalidates after its source changes. A completed
  count retains its original answer after another row is inserted. Jobs are
  explicitly cancelled afterward, without adding a scheduler.
- Six upgrades preserve stable backing, including interruptions during copy and
  validation. Copy transforms the accumulated 28 records, widening indexed score
  values from Nat64 to Nat128 and adding 1,000. Source and target ordinary access
  remain closed before publication. Rebuilt counts, both index orders and groups
  match the transformed model; target writes and reads remain valid through
  bounded retired-source cleanup and another upgrade.

In 0.23.6 the three-entity fixture mounts Canic 0.219.0’s typed endpoints over
the workspace IC DB engine. The independent driver sends all ordinary batches
and full snapshot queries through the mount. The synthetic application admits
its own canister principal, rejects an anonymous write, and exposes the parent
count through its typed inspection method. The same authorized update mount
starts, resumes and cancels retained item counts. An unrelated write and an
upgrade preserve progress. A source write invalidates a running count. A count
completed at 12 still returns 12 after another insert. The application uses
Canic’s message time for its one-hour deadline. After expiry, cancellation
releases the handle and a stale resume preserves the backing. An anonymous
caller holding a valid handle cannot cancel it. The sparse listing uses the same query mount as the snapshot.
One candidate per call yields two empty continued pages before the matching
item. After the first page, the driver upgrades and retries with a different
score threshold, malformed cursor bytes and an anonymous caller. Each refuses,
and the original cursor still completes in index order.

The migration driver keeps an empty source page’s continuation for the same
parent and minimum score across copy and validation. After upgrades in each
phase, both schemas refuse the listing with the maintenance error. Publication
opens the target, where presenting the source cursor returns a cursor error.
A fresh target listing uses the widened score type and returns its first page
before retired-source cleanup with a one-candidate budget. After cleanup and
upgrade, the caller resumes the same cursor with the default eight-candidate
budget. The complete sequence of IDs must match the independent model.

The same run pauses an item count before maintenance. During copy and
validation, resumes against either schema receive `Maintenance` and preserve
stable backing. After publication, the target refuses the source handle with
`InvalidJob`. The caller cancels it during retired-source cleanup and starts a
target count after the final item write. The new count checkpoints before an
upgrade. After cleanup and another upgrade, retrying cancellation of the old
handle preserves every stable byte. Resending the new count’s first advance
returns its existing checkpoint. The count then completes with the 13 items
in the independent model.

Migration uses a private fixture control. The signed HTTP CLI test uses the separate
pinned Canic application and its inspection protocol.

The 0.23.6 driver also submits the same three-record insert during interrupted
copy, validation and retired-source cleanup. It creates a link, its item and the
item’s parent in dependent-first order. After an upgrade in each pre-publication
phase, both source and target refuse the batch with the maintenance error and
preserve the full stable backing. After the first cleanup chunk the source still
refuses it, while the target accepts it. The driver upgrades again and checks
the target against the independent model after every remaining cleanup chunk.

The fixture found no product defect in this envelope. It supplements the separate
backing-write trap, instruction-exhaustion, growth-refusal and migration-cancellation
probes; it does not replace them. It does not establish random-history coverage,
continuous-write aggregate completion, rich-type parity or large-dataset bounds.

Selected complete update measurements (opening, preparation, commit and the
caller-side read for read/modify included; Wire decoding/encoding excluded from
the instruction counter):

| Journey | Samples | Instructions | Observed cycle-balance decrease |
| --- | ---: | ---: | ---: |
| Insert three-record reference chain | 12 | 905,594–1,386,827 | 7,941,761–8,424,930 |
| Delete entire chain in one batch | 12 | 1,049,291–1,119,600 | 8,083,387–8,153,826 |
| Read item, change score, replace | 13 | 659,373–774,069 | 7,668,499–7,783,195 |
| Repoint an item to another parent | 12 | 683,288–736,553 | 7,692,414–7,745,680 |
| Exchange two unique codes | 12 | 726,491–767,428 | 7,751,221–7,792,288 |
| Identical replacement | 13 | 238,672–253,553 | 7,247,801–7,262,679 |

The 612 complete read checks cost 598,714–2,041,805 instructions each. One check
includes all three entity scans, metadata, two item-index queries and grouping;
it is not the cost of a single lookup. These samples follow update calls with an
initialized host runtime. Post-upgrade reopening is checked separately, without
claiming a cold/warm performance comparison. Cycle-balance deltas also include
transport/platform costs and potentially periodic query charging; they are not
isolated commit-compute costs. For example, one refused-delete sample has a larger
cycle debit despite comparable execution instructions. No matched legacy run or
general speedup is claimed.

The feature-enabled host is 1,069,948 raw / 1,017,816 code bytes, including existing
unrelated qualification endpoints, both schemas, jobs and maintenance. This is
not comparable with the small scalar/count host. SHA-256:
`2b9a39df550b30f4a73ba2d5ccb41be89e24030840c676991967f36fcaa3a4e8`.
`target/evidence/mixed-lifecycle/` retains the host, compiler/build receipt, selected
lock, source HEAD/diff, explicit fixture sources and test log. The frozen IcyDB
count regressions and final-batch uniqueness rule inform these checks; no legacy
executor or journal code is copied, and neither IcyDB nor Canic is modified.

## Numeric and schema contracts

Run `make m0-contracts` without PocketIC setup. These native witnesses use the
existing driver package, with no new package, durable state or product API.
Schema fingerprint qualification uses the approved SHA-256 implementation through
the dev-only `sha2` dependency (registry-verified 0.11.1, already resolved transitively).

The decimal candidate takes an i128 coefficient and scale 0–38. Its canonical
ordered key makes `1.0` and `1.00` equal. An independent fixed-precision decimal
oracle checks 91 boundary/scale values in 8,281 pair comparisons, then verifies
uniqueness acceptance and grouped counts. Negative extremes, zero, equivalent
scales and large adjacent integers that collapse through f64 are included.
The 41-byte key is a deliberately simple feasibility construction, not a selected
storage format: its size and conversion costs need Wasm and index measurements.

Separate witnesses cover finite f64 ordering with equal signed zeros and refusal
of non-finite values, all four limbs of a U256 stand-in, and optional-decimal/ID
composite order against component comparison. They do not qualify numeric
arithmetic, aggregate precision/overflow, mixed-type promotion, Float32, production
codecs, supplier integration or the complete retained type surface.

The earlier M0 schema witness serializes one bounded canonical contract with field names,
explicit entity/index IDs (superseded by M1 logical names), named enum variants and versions for row/key codecs, comparison,
normalization, absence ordering, constraints, defaults/timestamps and supplier
format. A literal byte oracle fixes the example; 19 changes to stored behavior/layout
change its identity, including field renames. Fields are ordered by their exact
names; declarations can reorder, but field names are not display-only labels.
Entity/index source labels with explicit IDs remain outside identity. Variant
renames change identity; reordering variant declarations does not. Index column order
remains semantic. Duplicate/empty/oversized field names, duplicate IDs, dangling
index fields and selected invalid bounds/versions refuse. Renaming a field without
updating its referencing index refuses; updating both still changes the contract.
Primary-key membership and component order are included, with empty, duplicate
and dangling key components rejected before fingerprinting. SHA-256 covers the
domain `ic-db:schema:v1\0` followed by the canonical bytes. Its golden vector was
independently computed with OpenSSL over literal bytes; declaration-order/display
changes preserve it and semantic changes do not.

This tests candidate identity inputs and the selected hash, not a durable manifest format,
runtime admission implementation or automatic detection of changed code. A codec
or comparator change still requires its author to change the declared version.
Positional codecs cannot assume declaration reordering is compatible. Existing
Wasm maintenance probes separately exercise admission and transformation recovery.

## Historical M0 row codec candidate

The retired M0 candidates exercised positional row layouts and bounded recursive
traversal with Wire. The final flat sample occupied 20 bytes, including a
12-byte fixture header and an empty sparse root block. The recursive sample
allowed eight nodes, three levels and a 512-byte payload. Neither layout was
deployed. The original experiments remain in the release history.

The generated [nested row](../crates/ic-db/tests/nested.rs),
[map](../crates/ic-db/tests/maps.rs) and [set](../crates/ic-db/tests/sets.rs)
contracts now exercise stored byte order, truncation, invalid tags, duplicate
keys and shared traversal limits. The [query](../crates/ic-db/tests/query_cases/mod.rs)
and [retained job](../crates/ic-db/tests/jobs.rs) suites exercise projection,
group selection, empty inputs, absence and bounded accumulation through the engine.
Wire transport limits remain covered by the downstream probe and installed endpoints.

## Live pages across writes and upgrades (0.22.2)

`tests/live_pages.rs` uses the existing `write` and `fluent_ordered` Wasm endpoints.
For each direction, it captures a cursor, moves the returned row after that
position and an unseen row before it, changes filter membership, inserts on both
sides, then upgrades before resuming. The removed old index entry is not needed
to recover the logical position. Ordinary tuple sorting/comparison supplies the
oracle; expected resumed IDs are `[4, 6, 7, 1]` ascending and `[3, 1, 7, 6]`
descending. The first returned row deliberately repeats. This proves the accepted
live browsing contract, not snapshot or at-most-once enumeration.

Each page examines at most one candidate and returns at most one 16-byte
projection. Nonmatches yield empty pages with forward progress. A 15-byte result
allowance refuses without skipping the candidate; the same cursor succeeds with
16 bytes. Changed-filter cursors refuse even when the new predicate would select
the same current rows. Raw backing remains unchanged by the upgrade/read/refusal
sequence. The focused Wasm run and strict Clippy pass; the run log is retained at
`target/evidence/m2/live-pages.log`. The artifact was rebuilt with the current
qualification lock (Runtime/macros 0.23.17); this is scoped behavior evidence,
not blanket qualification of the concurrent dependency refresh.

Frozen IcyDB `6d421e3`, `db/cursor/boundary.rs`, supplies the ordered-boundary and
direction principle. IC DB keeps its existing compact logical position; no legacy
`Value` slots, cursor hierarchy or new runtime mechanism are copied.

A second installed case uses the existing `reference_batch` endpoint to delete
the cursor row and its dependent in one batch. After upgrade the old cursor still
seeks to the next key; after reinsertion at the identical primary/index key and a
second upgrade it returns the same next page. A fresh enumeration sees the new
payload. Literal remaining IDs `[2, 3, 4, 5, 6]` and `[6, 5, 4, 3, 2]` check both
directions independently, with one-candidate pages and unchanged backing during
upgrade/reads. This retains the visibility obligation from frozen IcyDB's
`positioned_data_overlay_retires_exactly_across_delete_and_reinsert`, without
copying its journal retirement mechanism. Both live-page tests and focused strict
Clippy pass; `target/evidence/m2/live-pages-delete.log` records the run against
Wasm SHA-256 `21f3571ab7318c2b0e7aec31366de07e0a51d9f33c01c85568dc602f7d72b658`.
These are current-supplier regressions to rerun at cutover, not evidence for the
rewritten Storage.

```sh
make m1-records-artifact
IC_DB_M1_RECORDS_WASM="$PWD/qualification/target/evidence/m1/records.wasm" bash scripts/with-pocketic.sh cargo test --manifest-path qualification/Cargo.toml --locked -p ic-db-m0-rollback-driver --test live_pages
```

`make m2-queries` includes this witness alongside existing query/sorting checks.

## Query composition contracts

The original four-row worked examples established the order of projection,
DISTINCT, group filtering and paging. The optional six-row example
`[10, None, 30, 10, None, None]` established counts of 6 rows, 3 present
values and 2 distinct present values, with a sum of 50. The standalone
accumulators have been retired. The current query and job suites exercise
these semantics on the database, including bounded resumptions, exact widened
totals and all-absent groups.

## Write rollback

Prepare the installed Rust 1.100.0 Wasm target and normal repository tools, then:

```sh
make m0-setup
make m0-rollback
```

Setup explicitly provisions PocketIC through Testkit's authenticated installer
under `.tools/m0-pocketic`; the probe only checks that prepared selection. Testkit
owns server and instance lifecycle. Cargo's artifact messages select the compiled
Wasm; the probe does not infer an internal target-directory filename.
The locked Testkit is 0.106.0 with PocketIC 16.1.0. Calls use raw client methods
and this workspace's explicit Wire codec/budgets; no `ic-testkit-wire` adapter is
required. Direct benchmark reads use `ic-host-artifacts` 0.80.1 for bounded
complete bytes and SHA-256 identity; the CLI uses `ic-host-text` 0.76.0.
Testkit's Artifacts/FS/Process dependencies still resolve to 0.79.0, so two
Artifacts versions are intentionally present until that separate API migration.
Tests use fresh instances and do
not need the reusable pools retired in Testkit 0.105.0 or the diagnostic reports
retired in 0.106.0. The CLI uses Text's retained escaping/width/table APIs, not
its removed domain formatters. No host package enters
the database product or deployed Wasm.
The earlier Testkit/Text adoption was qualified with native/Wasm Clippy, record/default/generator and
endpoint-boundary Wasm tests, the schema fingerprint oracle and the matched scalar
comparison. Earlier probe runs retain their own dependency evidence; this refresh
does not relabel every historical M0 result as a new run.

Artifacts 0.80 removed the Wasm inspector. The benchmark-only `tests/artifact`
helper now derives export names and code-section payload bytes with `wasmparser`
0.263.0 and validates the complete module before returning facts. It retains
the 32 MiB input, 128-section/export and 32-custom-section limits; byte admission
now happens while reading rather than after an unbounded file read. No supplier
inspection framework, mutable file API or product dependency was copied into IC DB.
Qualification covers independent literal Wasm measurements, malformed/truncated
and duplicate-export refusals, byte/custom-section limits, affected benchmark
callers and the six preserved query-growth artifacts. Their raw/code byte counts
and SHA-256 identities must match the prior receipt; runtime samples do not rewrite
historical measurement evidence. Run the focused native boundary check with:

```sh
cargo test --manifest-path qualification/Cargo.toml --locked -p ic-db-m0-rollback-driver --test artifact_admission
```

The fixture uses published IC Storage collections with one row map and two index
maps. Wire/Platform exports are private experiment controls, not product endpoints;
the product's Canic adapter remains separate. Every operation cold-opens storage.

The probe forces allocation growth and injects traps after reservation, row write,
each index write, and after the complete batch returns to surrounding application
code. It compares the entire stable-memory image before/after failure through
PocketIC, independently of database lookup, and enumerates each map separately.
It also checks pre-write refusal, uniqueness refusal, normal success, same-code
upgrade, and two negative controls: normal error after a partial row write retains
the partial state; normal error after a complete batch retains the complete batch.

This does not qualify internal supplier failure windows, instruction exhaustion,
cross-message callbacks, intra-batch constraint semantics, migration or performance.
It is evidence for the synchronous commit candidate only. A native panic is not
an IC rollback substitute. No live network canister is deployed.

See the [system design](../docs/design/ic-db-system-design.md) for current findings
and remaining M0 decisions. Aggregate scaffold CI does not run this probe.

## Final-state batches

`make m0-batch` uses additional controls in the rollback canister on a separate
fresh installation. The single-row and batch controls use different toy layouts;
do not mix them in one instance. No package or durable staging/journal is added.
This model uses numeric stand-ins for users, mappings and principals: IDs 1–16,
present principal values 1–100 (zero stands for absence) and at most eight commands
per batch. It is not a rich
codec, generic constraint engine or public database API.

Preparation builds only the bounded intended row changes in memory. It refuses
duplicate targets, conflicting principal ownership and invalid final references
before persistence. It accepts a mapping created before its user in request order,
unique-value swaps, and releasing/acquiring a principal across different mappings.
Commit removes touched old index entries, applies rows, then adds new index entries.
Five trap boundaries prove that partial removal/replacement restores the entire
stable-memory image; expected refusals also leave it unchanged.

The unique index has explicit present-only membership. Several mappings may have
an absent principal; no zero-key unique entry is stored. Absence-to-presence
conflicts refuse, while one batch may release a present value by setting absence
and assign it to another mapping. Returning every principal to absence empties
the unique index without removing rows or reverse references. Five trap boundaries
also cover that transfer; complete row/index expectations and same-code reopen
include absent values. This numeric sentinel is fixture encoding, not a proposed
optional-value codec or a proof for composite/nested partial indexes.

Restricted deletion uses a reverse `(user, mapping)` index and consults final batch
values. Deleted/repointed references do not block the user deletion, while an
untouched reference after the changed prefix does. Every skipped reverse entry
requires a distinct batch command, bounding examination by batch size plus one.
Deleting an unrelated user examines zero candidates despite other users' mappings.
An independent complete row/index oracle verifies accepted outcomes and reopen.
Every mapping must have a user; a user need not have a mapping.

Production byte/instruction limits, rich/nested references, malformed index
rejection, full constraint combinations and crash windows inside supplier calls
remain outside this small witness.

## Bounded reads and ordered DISTINCT

`make m0-reads` uses separate read controls in the existing rollback canister on
a fresh installation. Do not mix the single-row, batch and read fixture layouts.
Eight fixed rows have an ID, optional score and price. The row map supports ID
order; a `(score, id)` index supports score order with absence first. Requests
whose chosen path does not provide their requested order refuse. A complete-sort
oracle demonstrates why sorting a limited primary-key prefix would be incorrect.

Work/output row limits are independently bounded to 1–8. Sparse residual filtering
can return an empty page with a continuation after the last processed candidate.
Candidate and row-fetch counts are reported separately. The success-byte budget
covers the actual Wire reply, including its continuation and counters. A row that
fits a new reply but not the current reply is retried; one that cannot fit alone
refuses. Small bounded error replies are outside that requested success budget.
The fixture re-encodes tentative pages to check sizes; this deliberately bounded
technique is not a selected product executor or performance optimization.

The DISTINCT witness projects only the score from its ordered index, returns
`Option<u64>` results, and suppresses adjacent equal keys across work/page boundaries.
It returns five distinct values from eight rows, including one absent value, with
zero row fetches and no retained seen-set or durable query state. It qualifies only
this ordered, unfiltered projection; arbitrary DISTINCT still needs its own bounded
state/access-path contract. The accepted product scope is unchanged.

Continuations bind canister, fixture incarnation, contract marker, operation,
predicate and logical position. Invalid bindings/positions refuse; same-code
upgrade preserves valid cursors, and explicit fixture reset invalidates them.
These unsigned cursors are validated seek positions, not trusted evidence that
the caller visited a prefix. They contain no authorization or resource entitlements.
General schema identity, authenticated cursor claims and real host policy remain
outside the probe.

Tests independently check complete output, actual encoded byte lengths, unchanged
backing after queries and explicit live behavior: inserts/deletes are visible;
ordering updates can repeat a returned identity or omit an unseen one; filter
membership changes can enter/leave the remaining enumeration. This does not
provide exact snapshot enumeration or justify accumulating exact aggregates over
live pages. Production instruction envelopes, full bounded sorting, arbitrary
predicates/types and filtered/unordered DISTINCT remain unqualified.

## Resumable aggregation

After the same explicit `make m0-setup`, run `make m0-aggregation`. The existing
native driver package also owns this focused test; a separate Wasm fixture keeps
the original rollback experiment's allocation and failure cases unchanged.

The fixed operation groups rows by `id % 3`, sums their values, retains completed
groups with sums greater than 150, and orders by sum descending then group ascending.
It admits IDs 1–12 and values 0–1000. Each advance processes at most three rows
and examines one extra row for exhaustion; finalization visits at most three groups.
There is one server-held job slot, a monotonic source revision and explicit job/
sequence tokens. Partial results never appear as output. Completed output retains
its captured revision after later writes. Cancellation clears fixed-size state;
the next job receives a new identity, so old requests cannot advance it.

The Wasm test checks exact results against a full-input oracle, replay without
double-counting, raw backing rollback between accumulator/cursor/sequence writes,
row/revision rollback, pre-write refusal, restored values, deletion, same-code
upgrade, self-invalidation avoidance, cancellation, sparse input and empty input.
Twelve rows finish in four quiet advances. In a synthetic schedule with a source
write between advances, five out of five attempts explicitly invalidate; none
silently restart. This is a correctness/feasibility result, not a representative
representative write-rate measurement or a liveness guarantee.

The source and fixed state use two Storage allocations and no write journal or
historical rows. The fixture's scalar contract ID represents only this fixed
schema/query/algorithm; it does not implement general identity admission. Caller
authorization, expiry, changed-code recovery, multi-entity inputs, arbitrary group
cardinality/types and production instruction/byte budgets remain unqualified.
These limits do not reduce the accepted product capabilities.

## Product retained aggregates

`make m2-jobs` selects the native job tests and a feature-selected records-canister
build using the actual product `AggregateJobs`, query scanner, exact reducers and
IC Storage allocation. The CLI's optional `retained-console` build shares the job
allocation without rollback fault controls. Testkit owns the PocketIC instance. Private endpoints
are test controls; production authorization and endpoint generation remain Canic's.

Native tests qualify counts beyond the synchronous 512-candidate budget,
sparse indexed filters, independent 64-KiB source-byte steps, exact signed/Decimal
cancellation across checkpoints, U256 preservation, all-absent results, query/
result/database/store binding, sequence refusals, same-code reopen, backwards
time, expiry/capacity/cancellation and safe slot reuse. Output/arithmetic refusal
preserves prior progress. Malformed cleanup input and unsupported store headers
refuse with backing bytes intact. Synchronous query tests separately qualify the
shared scanner and reducers.
Average cases additionally cover unequal step sizes and present counts, positive/
negative even ties, absence versus zero, 1025-row cancellation at scale 28,
reopened denominators, operation/result-scale mismatches, U256 conversion after
division, and finalization refusal without a scale fallback or lost checkpoint.
Grouped-count cases use an independent complete-input count/sort oracle, including
521 rows, multi-field/absent keys, sparse indexed input, empty input, selection
bindings and output refusal. Separate probes exceed group cardinality and the
16-KiB whole-job bound even when selection hides groups, preserving backing bytes.
Reopening reconstructs comparison keys; malformed group counts refuse intact.
Grouped numeric cases add 522-row complete totals, all-absent groups, signed
rounding ties and selection on rounded values, reopened cancelling totals and
denominators, Decimal/U256 preservation, operation/key/scale mismatches, excluded
overflow and output/frame refusals. A malformed nonzero total with zero present
count refuses intact and remains explicitly cancellable.
Field-count cases distinguish 520 rows from 260 present operands, count empty
blobs/text/collections, reopen zero-count groups and bind required as well as
optional fields. Unknown/mismatched fields and output refusals preserve progress.
Retained DISTINCT cases use an independent tuple-set oracle over 521 rows and
reopen across varied work bounds. They cover empty/all-absent input, zero values,
UTF-8/embedded-NUL keys, duplicate suppression across steps, cardinality/frame
refusals, changed projection/terminal, output refusal, revision invalidation and
malformed/duplicate saved keys. Corrupt payloads refuse intact and remain cancellable.
Grouped DISTINCT cases compare 521 rows with an independent map of sets, including
overlapping projections, absent tuples and completed selection. Reopen/binding/output
checks preserve exact sets; separate probes exercise group cardinality, per-group
cardinality and the combined frame bound. Two independent full 32-key sets succeed.
Sparse/empty input and malformed inner keys have explicit results/refusals.
Completed-page cases cover aggregate ordering/ties and total limits, cursor retry,
reopen, later source writes, expiry, foreign/pending/reused jobs, malformed and
out-of-range positions, byte-budget retries and oversized first groups. Count,
field/DISTINCT count, sum and average pages share selection and conversion. Paging
cannot hide an excluded overflow; non-resume terminals refuse the modifier.
Scalar extrema additionally cover cross-chunk winners, retries/reopen, historical
completed results, empty/absent/zero/extreme integers, UTF-8 and embedded-NUL text,
operation/field/query binding, invalidation and exact output/frame refusals.
Malformed presence markers/optional tags refuse intact and remain cancellable.
Provisional winner size is independent of completed output allowance.
Grouped extrema compare independently calculated winners across 521 rows, reopen
and completed pages. Cases cover empty/all-absent and overlapping projections,
selection bindings, ordering ties, byte retries, historical results, UTF-8/NUL
winner ordering, group/frame caps despite excluded output and malformed winners.

The Wasm witness injects traps during creation and each measured checkpoint
backing-write position, then after a successful advance returns to application
code. It compares the complete stable-memory image, including allocator metadata.
A trapped source write preserves the revision; no-op and unrelated-entity writes
allow completion. Same-code upgrade preserves unfinished scalar and grouped state;
retries do not double-count. Real source changes invalidate running jobs; completed totals retain
their captured boundary until expiry. Explicit bounded cleanup frees slots and
stale handles cannot cancel later occupants. Average checkpoint and later
application traps also restore complete backing bytes, as do grouped checkpoint
and later application traps. Grouped sums/averages receive both trap probes and
same-code upgrade/retry/completion checks. This qualifies scalar/grouped
count/sum/average and scalar/grouped DISTINCT count. A separate scalar min/max
witness checks checkpoint/application traps, upgrade, retry, invalidation and
completed historical winners. Grouped min/max additionally qualify checkpoint and
application traps, unfinished upgrade recovery, completed paging across a second
upgrade/source write, retry, invalidation and expiry. It does not establish
physical-memory shrink or completion
under sustained writes. Initial quotas are design bounds, not peak-memory or
performance claims. The earlier fixed M0 grouped probe remains separate evidence.

The current driver uses the same executable across upgrades. The historical
grouping run used a scalar predecessor with SHA-256
`3602176165900fc7ad6475ad273b7e28f0d29cbcc0888c5a02da7e9ba6b1785c`,
retained at `qualification/target/evidence/m2/scalar-jobs-before-grouping.wasm`.
Its unfinished count/sum/average jobs resumed in that run.
The numeric grouping run also selected `IC_DB_M2_GROUP_COUNT_JOBS_WASM` for the
intermediate grouped-count predecessor, SHA-256
`70998b9a5bcce9abbc60a019ed9853d257e237cb4ef6549f453b2e49f472ebad`, retained at
`qualification/target/evidence/m2/count-groups-before-numeric.wasm`. Its unfinished
grouped counts resume under the numeric grouping implementation without migration.

The 0.11 field-count run selected the pushed 0.10.0 checkpoint artifact for both
predecessor steps, SHA-256
`fcc68105c9b20de36584ad8a7a53e8886a2424ac949bbeffc4947dd2d7640ea4`, retained at
`qualification/target/evidence/m2/v0.10.0-jobs.wasm`. A second Wasm test saves
scalar/grouped counts of an absent Document note, verifies backing-write and
later-application rollback, then upgrades and completes with zero counts.
The DISTINCT run additionally supplied `IC_DB_M2_FIELD_COUNT_JOBS_WASM` to this
second test, using the prior verified field-count artifact with SHA-256
`988ede03d5722dc39dbf064f0b1e393c88ffc1c1823ebd56ca242b4cccf01275`, retained at
`qualification/target/evidence/m2/field-count-before-distinct.wasm`. The first
test also checks DISTINCT backing-write/later-application traps, upgrades an
unfinished set, retries and completes with two categories across six rows.
Grouped DISTINCT adds both trap probes and same-code upgrade/retry, completing
two groups with one distinct category each. The grouped run supplied
`IC_DB_M2_DISTINCT_JOBS_WASM` for the intermediate scalar-DISTINCT predecessor,
SHA-256 `664aaa344ecb77b2454b72365d23ab82e6c2ec4b70935e671333a2ba9ad58080`, retained at
`qualification/target/evidence/m2/scalar-distinct-before-grouped.wasm`. Its saved
scalar DISTINCT set resumes under the grouped implementation without migration.

A third Wasm test qualifies completed-group pages, final-progress/first-page and
later-application rollback, and continuation across source changes and upgrade.
The historical run also paged a job completed by the prior executable, selected with
`IC_DB_M2_GROUP_PAGES_PREDECESSOR_WASM`: SHA-256
`3fe0851839f25583ff1ac2277123fd0770f36c53c49f637e4478ff87e8604e6a`, retained at
`qualification/target/evidence/m2/group-distinct-before-pages.wasm`. The API now returns GroupPage rows/continuation;
job bytes remain unchanged. The CLI keeps its synchronous `query` terminals and
adds `aggregate Entry`, `aggregate Document` and `aggregate DecimalRow` to demonstrate retained progress
and completed pages. `make m2-cli` selects the console feature and tests fourteen
Entry selectors against
independent fixture results, a twenty-nine-job session that proves slot cleanup,
bounded partial progress, one-group pages, invalid commands and byte refusal.
Twelve query-control cases distinguish input filters from completed-group
threshold/order/total limits, cover Decimal/widened-integer operands, ordering
ties, sparse/empty input, empty selected output and scalar totals under `--limit 1`.
Twenty-six Document cases cover twenty scalar/grouped selectors plus input and
group controls: absent notes, present zero priority, signed score sums, empty
input and empty selected output. Invalid entity/filter/selector combinations
refuse. Fourteen DecimalRow cases cover ten count/sum/average selectors and
completed-group controls over signed fractional inputs and all-absent optional
inputs. Every supported entity reuses synchronous query input-filter validation.
Paired synchronous/retained CLI cases cover text, signed, fractional and
full-width integer group thresholds, inclusive bounds, absent results, inverted
ranges and filter/order/limit/page composition, plus required/optional Decimal
extrema and their exact fractional bounds, plus field/DISTINCT counts that
distinguish absent values and zero counts. Count thresholds stay Nat64 even for
Decimal fields. Direct query cases check that equivalent Decimal spellings and
signed zero deduplicate before and after upgrade, without changing stored bytes.
Incomplete retained steps emit no
result tables. Direct Wasm query cases check invalid
syntax, integer fractions, numeric overflow, excess Decimal precision and the
64-byte text bound, including Decimal admission after upgrade. Retained CLI
refusals cover integer fractions, signed overflow and excess Decimal precision.
Upper-bound refusals include invalid operands even when the lower bound would
exclude every group, and group modifiers on scalar aggregates.
The focused `console_text` Wasm test changes stored notes to distinguish absent
from empty, lexical from numeric order, and literal `None` from absence. It checks
64-byte UTF-8 bounds, invalid upper bounds even after an excluding lower bound,
unchanged query bytes, and retained resumption across upgrade. Changed text bounds
refuse without changing the saved checkpoint. Both min and max use the existing
product comparator; no adapter-side text normalization is introduced.
As of 0.20, empty or whitespace-containing CLI bounds also work in the console
using single/double quotes or backslash escapes. Native parser checks compare
exact fluent operands, including Unicode and literal shell metacharacters;
the terminal regression checks quoted queries and recovery after an incomplete
quote without executing a database call. Each physical command line remains
bounded; a trailing backslash does not continue onto another line.
It also preserves the existing installed-layout query/schema and product-record
checks. `make db` installs this console fixture without starting the program.

### Controlled product aggregate contention (0.18)

Run the focused product write-schedule and shared-capacity witnesses:

```sh
make m2-contention
```

It shares `m2-jobs-artifact` with `make m2-jobs`, which also selects this test.
The existing private `write`, `job_start`, `job_advance` and `job_control`
endpoints exercise the actual engine and supplier; no new endpoint, product state
or host scheduler is introduced. Testkit owns the local PocketIC instance.

The dataset has 96 entries with independently calculated amounts
`id * 10 + id % 2`. In the schedules below, each advance permits 12 candidates. The successful runs
need nine advances: eight process 96 rows and the ninth observes exhaustion.

| Intervening messages | Observed result |
| --- | --- |
| None | Complete, sum 46,608 |
| Unrelated entity write after each running step | Complete, same revision and sum |
| Same-value source replacement after each running step | Complete, same revision and sum |
| Source write followed by a trap after each running step | Complete, same revision and sum; full backing restored by each trap |
| Refused duplicate insertion after each running step | Complete, same revision and sum; full backing unchanged by each refusal |
| Source change after the first step, three explicit attempts | All invalidated after 12 examined rows, without a result or hidden restart |
| Fresh attempt after those writes stop | Complete, sum 46,610 for the newly captured revision |

The 0.23.6 probe starts the same sum one, two, three or four advances before a
committed source write. At 12 candidates per advance, all four jobs invalidate.
At 48, the jobs with three or four advances available complete with 46,608.
Two advances process all 96 candidates but leave exhaustion unconfirmed, so a
write at that point still invalidates the job. Each attempt restores the initial
row values. These four deterministic offsets measure the completion boundary
for this fixture. Production completion rates depend on application traffic.

One contended attempt restores the old row value and upgrades before resuming;
it still invalidates. Retrying an invalidated handle preserves its outcome, and
explicit cancellation makes that handle unusable. Completed output keeps its
captured revision and value after a subsequent source write. Job-checkpoint
writes never invalidate their source.

These are deterministic execution schedules, not wall-clock load or performance
measurements. They demonstrate the accepted possibility of starvation and
recovery after a quiet interval; they do not establish its frequency for a real
application, high-cardinality group finalization costs or completion guarantees
under continuous source changes. The historical M0 aggregation probe above
remains candidate evidence, separate from this product-level check.

### Shared retained-job capacity (0.19)

The `shared_jobs_preserve_isolation_capacity_and_stale_handle_refusal` witness
uses all 16 existing aggregate slots: grouped sums, grouped counts and grouped
DISTINCT counts over six Entry rows, plus optional-note counts over one Document row.
It reuses the same four private controls and adds no product dependency to the
native oracle. Expected grouped totals come from literal fixture tuples.

The installed Wasm checks:

- Full capacity refuses without modifying backing, both before and after upgrade.
- A query-mismatched handle refuses intact. Cancel/refill changes handle identity;
  stale resume/cancel cannot affect the replacement job.
- A committed Entry write invalidates unfinished Entry jobs without exposing
  partial results. Document jobs complete unaffected; an already completed grouped
  sum retains its old revision and exact result.
- Completed and invalidated jobs still occupy capacity until explicit cleanup.
  Cancelling all jobs permits 16 replacements, which complete with the new sum.
- Across three upgrades, progress and bytes persist. Expiry cleanup removes
  3/3/3/3/3/1 jobs with limit 3, then zero; a fresh job can start afterward.

This proves scoped logical capacity/isolation and recovery behavior. It is not a
performance comparison, physical allocation-reuse claim or large-dataset bound.
Run just this witness with the prepared PocketIC server:

```sh
make m2-jobs-artifact
IC_DB_M2_JOBS_WASM="$PWD/qualification/target/evidence/m2/jobs.wasm" \
bash scripts/with-pocketic.sh cargo test --locked --manifest-path qualification/Cargo.toml \
  -p ic-db-m0-rollback-driver --test jobs_contention shared_jobs_ -- --nocapture
```

### Retained variable-sized values (0.21.0)

Run only the variable-sized value witness after preparing PocketIC:

```sh
make m2-jobs-artifact
IC_DB_M2_JOBS_WASM="$PWD/qualification/target/evidence/m2/jobs.wasm" \
bash scripts/with-pocketic.sh cargo test --locked --manifest-path qualification/Cargo.toml \
  -p ic-db-m0-rollback-driver --test jobs_envelope retained_text_winners -- --nocapture
```

`make m2-job-envelope` and `make m2-jobs` also select it. Three private,
`aggregate-jobs`-only controls write existing fixture entities and construct
typed product operations. They do not change the ordinary console, authored
fixture schema or stored format. Native literal tuples and standard string
comparison provide the independent result oracle; the driver imports no product
codec or reducer. Whole stable-memory snapshots check refusal/upgrade preservation.

Checked on 2026-11-17:

- Twelve Document rows form six groups containing absent/empty text, an embedded
  NUL prefix pair, Unicode, equal winners and a 64-byte UTF-8 value. Both grouped
  minimum and maximum advance two candidates at a time, survive heap-losing
  upgrades and return three exact pages in descending aggregate/key-tie order.
  All-absent groups survive with no winner. An output budget of one byte permits
  accumulation but refuses completion intact; retrying with sufficient output
  space succeeds from the same saved sequence.
- Thirty-two EnvelopeRow records use 480-byte text values. The group key includes
  `id` and that text; the winner is the text itself. Sixteen key/winner pairs fit
  the 16 KiB checkpoint, while the seventeenth refuses before the 32-group ceiling.
  A result limit of one does not hide that state exhaustion. Retrying after an
  upgrade refuses with exactly the same backing and checkpoint.
- Explicit replacement with 128-byte values invalidates the old run. A new run
  completes all 32 groups and yields eight four-group pages across another
  upgrade. An insufficient final-output allowance preserves its initial checkpoint.
- A Blob maximum containing non-UTF-8 bytes survives a checkpoint and upgrade.
  Insufficient output space refuses with unchanged backing; retry returns the
  literal byte vector intact through the existing typed result mapping.

The local receipt is `target/evidence/m2/jobs-values.log`; it records instructions
and observed whole-call cycle charges for advances and pages. The qualified Wasm
SHA-256 is `2d6a7786c51a6e0389c2fa630e72f88581d670672caf0e53c79d98799e7e3cfc`.
Cold accesses follow real upgrades and remain distinguishable in the call sequence.
These are scoped correctness/resource checks, not a matched IcyDB benchmark or a
claim about all variable-sized types. Frozen IcyDB `6d421e3`'s text ownership/null
regressions in `aggregate/value_reducer/tests.rs` and
`aggregate/contracts/state/grouped/tests.rs` inform the preserved behavior;
their in-memory reducer implementation is not copied.

### Retained Decimal averages (0.21.0)

```sh
make m2-cli-artifact
IC_DB_M1_RECORDS_WASM="$PWD/qualification/target/evidence/m2/console.wasm" \
bash scripts/with-pocketic.sh cargo test --locked --manifest-path qualification/Cargo.toml \
  -p ic-db-m0-rollback-driver --test console_aggregates -- --nocapture
```

`make m2-cli` and `make m3-cli` select this witness in their existing console
rosters. It uses the unmodified `decimal_batch` and console start/resume/cancel
handlers, the ordinary DecimalRow schema and real product jobs. No endpoint,
reducer, stored representation or new supplier requirement is introduced.

Checked on 2026-11-17: thirteen four-row datasets, each with scalar and grouped
averages at result scale 2, survive thirteen real upgrades. Literal input/result
strings form the independent oracle; no product arithmetic or codecs enter the
driver. Input advances in unequal 1/2/1-candidate chunks, followed by explicit
exhaustion. Replaying a pre-upgrade sequence neither rescans nor returns a prefix
average. Coverage includes:

- Positive and negative ties rounding toward the even final coefficient:
  1.245 → 1.24, 1.255 → 1.26, -1.245 → -1.24 and -1.255 → -1.26.
- Half-cent results round to present zero; absent inputs do not enter the
  denominator. All-absent input yields no scalar result and an absent grouped
  value, distinct from a present zero.
- Unequal chunks retain the complete sum/count, rather than averaging rounded
  chunk averages. Repeated maximum/minimum scale-2 coefficients finish with a
  fitting average even though the intermediate sum exceeds i128. Opposite large
  totals cancel across the upgrade and subsequent chunks.
- A final output refusal preserves all backing bytes; retrying the same sequence
  with adequate output space completes correctly. Ordinary upgrades preserve
  backing exactly, and completed jobs are explicitly cancelled.

The local receipt is `target/evidence/m2/console-values.log`. The console
Wasm SHA-256 is `acb67e37c4e3f03eced5bed095221efd30e1e3d49df2936c501f25c5063ad8b4`.
This extends retained-operation evidence; earlier synchronous Decimal checks
remain separate. It is not a performance or full IcyDB-parity comparison.
Frozen IcyDB `6d421e3`, `db/numeric::average_decimal_terms_checked` and
`aggregate/value_reducer/tests.rs`, supplies the sum/count, absence and typed
overflow lessons. IC DB deliberately retains widened totals and the agreed
declared-scale/ties-to-even result contract rather than copying IcyDB's adaptive
division precision or bounded Decimal running sum.

### Retained aggregate envelope (0.20)

```sh
make m2-job-envelope
```

`make m2-jobs` also selects `tests/jobs_envelope.rs`. The existing job fixture
adds grouped DISTINCT selections (`category` key, distinct `amount` or `(id, amount)`) and
private measurement wrappers around its existing advance/page/control handlers. They are
selected only by `aggregate-jobs`, not the normal console or product. The product
now owns a separate 16 KiB whole-job bound; rows remain at 4 KiB. Encoder/decoder
primitives are shared, without public budget setters or a second codec.

The first dataset has 93 rows in 32 groups, with `1 + category % 5` rows per
group and `amount = id * 10`. Independent native tuples establish counts, sums,
integral averages, count filtering (`>= 2`), descending aggregate order and
ascending key tie-breaking. All input is consumed before a separate exhaustion
call finalizes the result. The test proves:

- All 32 groups fit for these count/sum/average shapes; 32 distinct categories
  accept subsequent duplicates. The 33rd group/distinct category refuses.
- A one-byte output allowance refuses finalization without modifying stable
  memory. Retrying with 128 bytes yields nine pages containing the exact 25
  selected groups. Replays and upgrades preserve both progress and output.
- Cardinality refusals preserve the entire stable-memory backing before and
  after upgrade. Old-sequence retries do not accumulate twice. Cancellation
  releases the job for a new, successful count.

A separate 1024-row dataset uses 32 groups and 32 distinct amounts per group.
Numeric grouped DISTINCT completes, including an upgrade after 512 candidates
with a checkpoint larger than 4 KiB. On the same input, distinct `(id, amount)`
tuples reach the **16 KiB whole-job frame** before either cardinality limit:
steps of 16 save 784 candidates; a refused step preserves that checkpoint,
including after upgrade. Steps of one then reach 790; candidate 791 refuses
without a write. Cancellation permits a fresh count of all 1024 rows. This is
an encoding-dependent boundary, not a 790-value product limit. Smaller chunks
cannot make a larger retained state fit; the 128 KiB transient bound does not
override the persisted frame bound. Larger values can exhaust the frame earlier.

The earlier 4 KiB numeric probe stopped at 293 values. Increasing the independent
job budget admits the complete 32-by-32 numeric case without raising group,
per-group DISTINCT, row, output or per-message work limits. Sixteen full frames
contain at most 256 KiB of encoded job records, excluding supplier/allocation
overhead. This is a starting budget, not a claim about arbitrary query completion.

The lifecycle extension fills all 16 slots with the 790-tuple checkpoints and
proves that another start refuses without changing storage. After an upgrade,
a source mutation invalidates one job without silently freeing its slot.
Cancellation and multi-job cleanup traps restore the complete stable-memory
backing, including allocator metadata. A successful cancellation permits a
replacement with a new handle; the old handle cannot cancel it.
No-expiry cleanup and an invalid removal limit perform no writes. Expiry cleanup
then removes 1/3/12/0 jobs with limits 1/3/16/16 across the same store. All 16 slots
are filled with near-limit replacements, old handles still refuse, and one
maximum-size expiry cleanup removes all 16. Logical reuse is established;
physical allocation shrinking or long-term supplier reuse is not inferred.
Cleanup examines at most 16 frames before deletion; its limit bounds removals,
not examined slots. The optimized lifecycle path borrows cursor/state slices
while validating the complete outer frame. The supplier used for this 0.20 measurement
provided `remove_discard`. Since the Storage 0.78 adoption in `46dfd3e`, the map
returns the removed value and IC DB discards it. Resume shares this
decoder and copies bytes only when it needs owned mutable state. One bounded
supplier read per inspected frame remains; this is not metadata-only storage I/O.
Stored bytes, lifecycle policy and corruption admission are unchanged.
Native negative cases keep valid identity/expiry metadata but truncate the tail,
append trailing bytes or corrupt its length: both cancellation and cleanup refuse
without deleting the earlier valid slot. Correctly framed opaque accumulator
bytes remain cancellable even when the reducer rejects their contents.

Current native qualification constructs a populated allocation with the previous
job header and checks that opening it refuses and preserves the full backing.
Installed qualification exercises checkpoint rollback, replay and reopening
with the current executable. Historical 0.20 probes used the 4 KiB artifact
(SHA-256 `ee01c24a829691f6fff20e4088613712f701c69cbf473a4743ede6c690d439e8`)
to qualify the promotion behavior that 0.26.9 removes.

Measured on 2026-11-16 with the pending 0.20 engine and qualification host,
Rust 1.100.0, IC Storage 0.74.1, Platform Runtime 0.23.14, qualification
Wire 0.24.3 and PocketIC 16.1.0 on its application subnet. The release-profile
fixture is 1,106,347 uncompressed Wasm bytes, 1,052,072 code-section bytes, SHA-256
`9fabafdb93a742606625f50bea3bc0dadfd9db5df32a402ebeef5ca0f9a05d39`.
It includes qualification controls; its size is not a production footprint.

| Selected operation | Instructions | Charged cycles |
| --- | ---: | ---: |
| Warm 32-group sum finalization | 982,321 | 8,082,194 |
| Warm 32-group average finalization | 1,386,264 | 8,485,073 |
| Warm count finalization, filter/order and first three output rows | 882,528 | 7,977,207 |
| First completed-page replay after upgrade | 2,138,861 | 9,233,817 |
| Subsequent three-row pages, maximum observed | 764,243 | 7,925,324 |
| Numeric grouped DISTINCT: 32 candidates taking retained state to 1024 | 6,986,953 | 14,075,043 |
| Numeric grouped DISTINCT: finalization at 1024 values | 6,455,613 | 13,554,268 |
| Tuple grouped DISTINCT: refused 16-candidate step just after upgrade | 6,772,683 | 13,858,461 |
| Tuple grouped DISTINCT: refused candidate 791, warm | 5,013,308 | 12,098,886 |
| Invalidate one 790-tuple job after a source change, warm | 4,461,004 | 11,549,071 |
| Cancel one near-limit job, warm | 713,803 | 7,796,049 |
| Check 16 near-limit jobs before expiry, warm (replacement set) | 1,598,695 | 8,621,443 |
| Cleanup first expired job from 16 near-limit frames, after upgrade | 2,202,431 | 9,225,894 |
| Cleanup all 16 near-limit replacements in one call, warm | 2,660,405 | 9,683,270 |

The matched pre-change fixture was 1,106,615 / 1,052,356 total/code bytes,
SHA-256 `b1e513bc311a6d81296e29375661b04f8445aa9968e04b22a5edc3546f5dbe82`.
With the same input, limits, sequence and supplier, full cleanup falls from
3,579,543 to 2,660,405 instructions (25.7%) and 10,602,408 to 9,683,270 charged
cycles (8.7%). Both perform 112 backing writes; ownership/return-value copies
changed, not deletion semantics. Empty cleanup costs 137,460 instructions and
7,160,134 charged cycles in the current fixture. Thus full cleanup adds 2,523,136
cycles above that baseline; the whole update charge is not database execution
alone. This is an IC DB before/after comparison, not new IcyDB savings evidence.

Instruction intervals include reopening, query admission, checkpoint work and
result conversion, excluding transport decode/encode. Finalization rows include
the exhaustion check and save; they are not isolated reducer microbenchmarks.
Cycles are the observed balance decrease around the entire isolated update,
including platform/transport charges. The runner emits each sample and artifact
identity; these are observations, not universal ceilings or a matched IcyDB run.
Rich keys, other arithmetic states, maximum transient memory and production
write rates need separate evidence. The lifecycle measurements cover the selected
near-limit numeric tuple frames, not every supported accumulator representation.

Frozen IcyDB `6d421e3`,
`crates/icydb-core/src/db/executor/aggregate/contracts/grouped/context/tests.rs`,
separately checks exact DISTINCT cardinality, duplicates at the limit and byte
ceilings. This witness carries those invariants to IC DB's retained-job boundary;
it copies no executor code or adjustable-budget framework. Existing shared-slot
and rollback probes remain responsible for their separate failure boundaries.
Borrowed inspection follows the existing owned codec's scalar-view approach,
also present in frozen IcyDB's `db/data/persisted_row/codec/scalar/mod.rs`:
validate framing once and materialize ownership only for the caller that needs
it. No additional legacy code, decoder or persisted metadata was introduced.

#### Near-limit job cleanup on Storage 0.78.8

The 0.28.2 worktree reran `make m2-job-envelope` with the locked Storage 0.78.8 adapter on PocketIC. Each of the 16 replacement jobs held 790 accepted candidates across 32 groups. Candidate 791 exceeded the 16 KiB frame limit. The same driver checks post-upgrade retry, rollback on a supplier write and an enclosing-message trap, and subsequent reuse of all 16 slots.

| Standalone cleanup update | Handler instructions | Whole-update cycles | Backing write calls |
| --- | ---: | ---: | ---: |
| Empty store | 297,565 | 7,320,620 | 0 |
| Check 16 replacement jobs immediately before expiry | 4,324,510 | 11,347,715 | 0 |
| Remove one expired job from a full store after upgrade | 5,429,914 | 12,453,746 | 116 |
| Remove all 16 expired replacement jobs in one warm update | 23,465,454 | 30,489,097 | 5,019 |

The 0.20 host on Storage 0.74.1 measured 2,660,405 instructions, 9,683,270 cycles and 112 backing writes for the full warm sweep. Both hosts reached the same tuple boundary. Engine, host and supplier revisions differ, so this comparison establishes the current operating cost without isolating the cause. Write calls count invocations of the instrumented backing memory and carry no fixed byte cost. The removal limit bounds the number deleted; even a sweep that removes none validates the occupied frames.

The measured Wasm SHA-256 is `d4fc8e9cdfdd1ca8805bac65c397d5bb0afb3ee8fb8f63c44fb6bc2b2e28be61`. The local run log is `qualification/target/evidence/m4-near-limit-cleanup/run.log`.

A [native map probe](https://github.com/dragginzgame/ic-db/blob/v0.28.2/qualification/experiments/job-cleanup/main.rs) isolates the supplier. Reproduce it at `v0.28.2` with `bash qualification/experiments/job-cleanup/measure.sh`. It creates the same header and 16 slots in each version, reads all slots, then deletes them in ascending order. The table counts only backing writes during deletion. Reading all slots issued zero writes in every case. Run `bash qualification/experiments/job-cleanup/measure.sh` from the repository root with both supplier versions in the Cargo cache.

| Value bytes per slot | Storage 0.74.1 writes / bytes | Storage 0.78.8 writes / bytes |
| ---: | ---: | ---: |
| 128 | 112 / 4,608 | 696 / 23,939 |
| 4,096 | 112 / 4,608 | 1,757 / 669,172 |
| 16,000 | 112 / 4,608 | 4,923 / 2,605,037 |

On 0.74.1, returning the old values and discarding them issued identical writes. Discarding 16,000-byte values saved 256,000 bytes of reads. On 0.78.8, deletion saves changed B-tree nodes, including their surviving inline values. Successive deletions can therefore write the same surviving job frame several times. This accounts for the payload-dependent writes in isolation. The PocketIC run includes actual job creation and reuse, and remains the source for cycle budgets. [Storage 0.74.1 removal](https://docs.rs/crate/ic-storage/0.74.1/source/src/ordered_map/mod.rs) · [B-tree removal](https://docs.rs/crate/ic-stable-structures/0.7.2/source/src/btreemap.rs) · [Node serialization](https://docs.rs/crate/ic-stable-structures/0.7.2/source/src/btreemap/node/v2.rs)

#### Fixed-slot job cleanup

The same `make m2-jobs` PocketIC envelope on Storage 0.78.8 exercised both layouts with the same candidate and frame limits. Both runs validated all occupied frames. The fixed-slot layout releases the selected frames by updating their lengths in the 32-byte directory.

| Cleanup update | Map cycles | Fixed-slot cycles | Fixed-slot handler instructions | Backing writes, map → fixed |
| --- | ---: | ---: | ---: | ---: |
| Empty store | 7,320,620 | 7,147,156 | 124,101 | 0 → 0 |
| Check 16 near-limit jobs before expiry | 11,347,715 | 8,045,418 | 1,022,363 | 0 → 0 |
| Remove one after upgrade | 12,453,746 | 8,371,717 | 1,347,992 | 116 → 1 |
| Remove all 16 in one warm update | 30,489,097 | 8,126,805 | 1,103,750 | 5,019 → 1 |

The full sweep used 73.3% fewer whole-update cycles and 95.3% fewer handler instructions. The qualification Wasm went from 1,375,194 to 1,358,065 bytes (SHA-256 `98749dfde6c457161a32df8f7d59250d661c4021da821ae0f236708b25a5ecea`). The allocation grows to the highest occupied frame as needed. Its maximum logical extent is five 64 KiB pages, even if some earlier slots contain small jobs. Cancellation and expiry release logical capacity without erasing payload bytes. The driver verifies complete backing preservation across injected and enclosing-message traps, reopening, stale handle refusal and reuse of all 16 slots.

## Identified maintenance and the local console

The product gate is now separately qualified with `make m3-maintenance`.
It uses the actual runtime and record fixture, with executable variants that
support transformation versions one and two for the same source/target schemas.
Native probes compare complete row/index/revision entries, exact manifest bytes,
identity bounds, malformed records and source-compatible cancellation/reopen.
Wasm probes test message rollback of freeze/cancellation, immutable identity
admission across upgrades, read refusal while frozen and restored writes after
cancellation. The copy witnesses exercise the actual
product `SchemaCopy` against fresh source/target allocations. It checks chunk
checkpointing, key preservation, rebuilt indexes, unique collisions across chunks,
wrong allocation pairs, bounded validation, publication and cancellation. Native
corruption probes remove rows/indexes/revisions and introduce stale indexes,
wrong owners, extra rows and malformed payloads. None may reach publication.
Whole-database cases additionally copy unchanged, changed and empty entities,
resume at entity boundaries, reject wrong entity order/pairing, validate cyclic
references and detect missing empty-entity revisions. Wasm probes copy references
before their targets, compare backing after chunk/validation/publication traps,
reject changed code and a recorded 0.16 executable, then publish and enforce
ordinary restricted deletion. A second journey constructs a dangling target
reference, refuses publication and resumes bounded cancellation to the original
source. The successive migration adds the empty ManagedRow and Document entities
to C. Writes stay closed while copying, and cancellation restores B. After
publication and upgrade, a batch transfers a copied Entry's sole incoming reference
from its old mapping to the first Document. An attempted transfer to a missing
Entry leaves the complete backing intact. The valid transfer is visible through
the Document index, and the Entry remains protected from deletion across another
upgrade and retired-source cleanup. The fixture also checks the initial ManagedRow
count and reads its first insert. Native corruption checks reject a nonzero starting revision or
count. A native schema-copy test checks the opposite direction: a copied row
gains an optional reference to a newly declared entity. Copying `Some(0)`
fails target validation and permits cancellation. Copying `None` permits
publication, after which one batch inserts key zero and links the migrated row.
The reverse index finds the row and restricts deletion of its target.
Entity removal and key remapping remain unsupported.
The managed-time witness renames timestamp fields and rebuilds their indexes,
preserving distinct creation/update times. Native checks reject role changes,
changed timestamps in a prepared chunk and validly encoded timestamp corruption
before publication. Wasm checks compare whole backing after refusal/traps, resume
across upgrades, reject a changed transformation version and query the rebuilt
timestamp index before/after an ordinary target update.
The maintenance-only source-page endpoint also checks byte-limit retry, oversized
rows, exact typed contents and continuation across upgrades. Native checks cover
source schema admission, corrupt rows/revisions, cursor separation from ordinary
queries and cancellation/edit/refreeze invalidation (including edits restored to
the old value). Raw backing comparisons prove reads/refusals do not repair data.

The current maintenance fixture refuses ordinary reads and writes while frozen.
After cancellation and a same-code upgrade, ordinary access reopens. A second
fixture with a different transformation version checks transition identity.
The historical cross-version freeze run used the 0.15 executable built from
`057fa51`.

The copy probe traps after target initialization, row/index copying, validation,
publication and cleanup,
compares complete stable memory, then resumes across upgrades. Changed executable
transformation identities refuse both copying and cancellation. Raw supplier
inspection verifies transformed row bytes; ordinary target admission stays closed
until validation and publication, and remains closed after cancellation. The
publication journey writes/reopens target after upgrades and verifies that source
stays retired and cannot be cancelled back into service.

The publication journey also runs bounded retired-source cleanup: traps restore
the entire chunk, mismatched transformation versions refuse, interrupted deletion
resumes, and repeated completion leaves backing unchanged. The retired manifest
survives and target entries remain identical. Set
`IC_DB_M3_RETIRED_PREDECESSOR_WASM` to a recorded 0.16 maintenance-feature artifact
to additionally check that older executable with partially cleaned source and
the live target. The first run used release-qualified source `92f3228` (released
as `v0.16.0`); without this optional artifact, only current executable versions
are covered. Neither probe claims physical shrink or allocation reuse.

The successive whole-database journey runs A → B, replaces/inserts records and
references in B, then runs B → C into a third fresh allocation. C adds a note field
and index; expected results are checked through that new index after upgrade.
For B → C, the host selects its ordinary read allocation from a stable cell.
The driver traps after updating that cell and both manifests, compares the full
backing, then upgrades and checks that a routed read still refuses during
maintenance. A successful retry routes reads to C after upgrade and after B
cleanup. Cancellation instead restores the exact B data, including intervening
writes. Stale A → B commands, changed transformation versions and cleanup of an
active source refuse without changing backing. A cleanup runs safely while B is
frozen; B cleanup after C publication preserves target queries and reference checks.
Initialization/copy/publication/cleanup traps restore complete backing. Bounded
loops require progress; repeated cleanup is a no-op. The driver reports physical
backing bytes after each publication and cleanup. These are fresh-allocation
measurements, not evidence of reclamation/reuse or a production migration envelope.

The 0.17 run with Storage 0.74.1 recorded the following whole-canister backing
(including fixture data and supplier overhead, not just migrated rows):

| Checkpoint | Bytes | 64 KiB pages |
| --- | ---: | ---: |
| A → B published | 2,752,512 | 42 |
| C initialized/partly copied; A cleaned | 3,276,800 | 50 |
| B → C published | 3,276,800 | 50 |
| B cleaned | 3,276,800 | 50 |

The third fresh allocation grew backing by 524,288 bytes. Logical source cleanup
did not shrink that allocation. These tiny datasets establish lifecycle behavior;
the selected larger envelope and failed-growth probe follows below. Repeated
allocation reuse needs separate evidence. Do not optimize product structure
around this supplier layout.

`make m3-maintenance-wasm` also builds `maintenance-faults` and runs
`product_capacity`. This variant reuses the ordinary commit-failure backing
wrapper. It copies 128 rows of 4096 bytes into eight indexes with 512-byte physical
keys, in at most 32-row/128 KiB chunks. It checks normal structural refusals and a
trap after the first backing write, then denies real physical growth. Failure must
leave complete backing unchanged. Retrying the same chunk after upgrade with growth
allowed must both grow and make progress. The independent envelope oracle (shared
with `write_envelope`) checks all 128 rows and 1024 index entries through bounded
raw pages. Validation and retired-source cleanup must finish within explicit call
bounds; maximum observed IC instructions are reported per phase.

The fault flag is heap-local, set within the tested message and cleared on a
normal return; traps roll it back with that message. The probe does not turn a
recoverable database/runtime error into a trap. It adds no product testing hook,
allocator or execution-budget machinery. Claims apply to this selected shape and
supplier version, not all combinations of references, types, heap sizes and tree
histories. Normal measurement/console builds do not enable this feature.

#### Maintenance cleanup against 0.35.0

The same fault-enabled capacity driver and canister instrumentation ran against
the 0.35.0 runtime (`4c2cd5a`) and the maintenance cleanup with Storage 0.80.6.
The first copy used an 8,191-byte allowance. The first validation page visited
32 physical entries. Charged cycles cover the entire update. The repeated
cancellation counter surrounds just the second successful call on the same
handle after cancelling an empty-row target.

| Operation | Baseline instructions | Revised instructions | Baseline cycles | Revised cycles |
| --- | ---: | ---: | ---: | ---: |
| First single-row copy | 3,505,686 | 3,483,656 | 10,535,453 | 10,513,423 |
| First validation page | 10,366,622 | 10,414,194 | 17,718,440 | 17,766,046 |
| Repeat completed cancellation | 11,917 | 303 | — | — |
| Most expensive copy chunk | 238,339,989 | 238,288,142 | — | — |
| Most expensive validation chunk | 133,349,501 | 133,528,516 | — | — |
| Most expensive retired-source cleanup chunk | 8,429,968 | 8,513,773 | — | — |

The maintenance fixture shrank from 1,348,640 to 1,347,551 uncompressed Wasm
bytes and from 1,284,431 to 1,283,311 code-section bytes. The two successive
migrations finished at 3,866,624 and 6,291,456 stable bytes on both builds.
Run `make m3-maintenance` to exercise the updated driver.

Across 12 installed `make m2-query-growth` variants, total Wasm and code sections
each grew by 149–154 bytes. The 8-to-32 entity slopes held at 2,640 bytes per
entity for direct reads, 3,439 for one fluent shape and 4,393 for eight shapes
(rounded). Across 53 warm fluent calls the change ranged from −2,304 to +1,182
work instructions and −3,120 to +1,500 whole-call cycles. On the 32-entity
eight-shape host, mode 10 used 207,331 → 205,962 warm work instructions and
7,432,725 → 7,429,605 cycles. The matching cold call used 202,998 work
instructions on both builds and 8,190,970 → 8,191,179 cycles.

A second matched run replaced the positional index components with named
`value` and `optional` fields in the runtime and generated code. Against the
maintenance-cleanup worktree, all 12 query hosts had identical total Wasm and
code-section byte counts. Work instructions and charged cycles matched on all
53 warm fluent queries, 12 cold calls, 24 inserts and 12 read/replace journeys.
The 32-entity eight-shape host measured 498,761 total bytes and 471,842 code
bytes, with the same 4,393-byte growth per added entity. The migration-capacity
fixture also changed how it constructs its source and target allocations. Its
first copy and first validation page each used 40 more handler instructions.

#### Query and retained-job hard cuts (0.36.0 worktree)

A temporary native trace compared the old and revised filtered-path selectors
across the 160 query tests. All 1,896 decisions agreed on the selected index,
encoded prefix, fixed component count, direction and coverage result.

Against the named-component fixture, `make m2-query-growth` measured six fewer
uncompressed Wasm bytes and six fewer code bytes on each of eight fluent hosts.
The four direct hosts matched their baseline sizes. The eight-shape 8-to-32
entity slope held at 4,393 bytes per added entity. Work instructions and charged
cycles changed by 0 to +180 across 53 warm queries and 12 cold calls. The 24
insert and 12 read/replace measurements matched their controls.

Against the Canic 0.276.0 mixed-history control, the installed fixture grew
from 1,328,095 to 1,328,763 Wasm bytes and from 1,264,826 to 1,265,491 code
bytes for the complete batch. Advancing the same retained count checkpoint
used 834,422 → 834,441 handler instructions warm and 966,890 → 966,909 after
upgrade. The corresponding update charges were 7,924,594 → 7,924,613 and
8,057,482 → 8,057,501 cycles. The driver checked the handle and checkpoint
backing on its matched warm and post-upgrade runs.

#### Byte-limited migration recovery (0.27.6 worktree)

On Storage 0.78.7, an 8,191-byte source allowance committed one 4,096-byte row and checkpointed before the next row. At that checkpoint a 4,095-byte allowance returned `RowTooLarge` with zero supplier writes or growth requests. With 4,096 bytes available, an injected trap after the first backing write restored the complete pre-call memory. After a canister upgrade, the same 4,096-byte allowance copied one row. The two successful single-row calls used 3,499,183 and 4,773,006 instructions respectively, including host admission.

The remaining 126 rows completed in chunks of 32, 32, 32 and 30 after retries with growth allowed. A second migration copied the indexed rows unchanged to a third named allocation and added an empty entity. After each publication and retired-source cleanup, the independent byte oracle matched all 128 rows and 1,024 index entries.

| Whole-canister stable allocation | A → B, build eight indexes | B → C, preserve indexes |
| --- | ---: | ---: |
| Source frozen | 851,968 bytes | 2,097,152 bytes |
| Copy complete | 2,097,152 bytes | 3,342,336 bytes |
| Target published | 2,097,152 bytes | 3,342,336 bytes |
| Retired source cleaned | 2,097,152 bytes | 3,342,336 bytes |

Initializing C brought allocation to 2,162,688 bytes. In total each migration grew physical storage by 19 pages of 65,536 bytes. Cleaning A before starting B → C did not prevent that growth. These measurements include supplier overhead and leave allocation-local free space and peak heap unmeasured.

With Storage 0.74.1, the 0.17 probe denied one initialization growth request and
one growth request in each of four 32-row copy chunks. Each failure preserved
backing; the same operation then succeeded with growth enabled. Copy retries
performed 4,671–5,969 backing writes per chunk. After publication and source
cleanup, all 128 rows and 1,024 index entries matched the independent oracle.

| Phase | Per-call bound | Maximum observed IC instructions |
| --- | --- | ---: |
| Target initialization | One fresh target | 1,497,721 |
| Copy | 32 rows / 128 KiB source bytes | 118,030,506 |
| Validation | 32 physical entries, plus bounded admission | 61,016,055 |
| Retired-source cleanup | 32 entries | 3,366,626 |

The measured interval includes host reopen/allocation admission, product work and
supplier calls, excluding transport decoding/encoding. These fault-enabled fixture
measurements establish completion for this workload; they are not an IcyDB
comparison, universal maximum or production heap/capacity proof. The selected
tests also reject a 33-row request and a 4,095-byte source-page budget without any
backing write or growth. The original ordinary-write and write-envelope probes
exercise the shared fault wrapper and byte oracle independently.

### Cross-chunk reference migration (0.18)

```sh
make m3-references
```

This focused Wasm probe migrates 256 rows forming 128 two-way reference pairs.
Each partner is 128 primary keys away, so the first 32-row copy chunk references
targets that have not been copied yet. The transformation adds a unique rank
index while preserving entity names and primary keys. Independent literal-byte
oracles check source rows/indexes and all 256 target rows plus 512 index entries.

The valid case resumes across upgrades during copying and validation, then
publishes and cleans the retired source. Deleting one referenced target refuses;
deleting its pair in the same batch succeeds. The invalid case introduces a
missing target in the last row: validation refuses after earlier checkpoints,
publication stays closed, and bounded cancellation restores source service.
Backing comparisons cover a trap on the first copy write, a later application
trap after a validation checkpoint, and normal refusals. Cleanup retains only the
recorded manifest in the discarded allocation.

After successful publication and pair deletion, the same probe repoints the
remaining 254 rows to one target (253 dependants and its self-reference). A
32-command batch deleting that target and 31 dependants must refuse without a
backing write. Two calls start from identical backing. One leaves the first
reverse-index entry live, and the other stages removal of the first 31 entries.
Eight explicit batches then remove the dependants, with the target included only
in the final batch. Literal row/index oracles check every intermediate result;
a late application trap restores a deletion batch, and deletion continues after
an upgrade. These are application-issued bounded batches, not automatic cascades
or a transaction spanning messages.

With Storage 0.74.1, the fault-enabled fixture recorded:

| Phase | Per-call bound | Maximum observed IC instructions |
| --- | --- | ---: |
| Copy | 32 rows / 4096 source bytes | 17,053,201 |
| Validation | 32 physical entries, plus bounded admission | 7,615,070 |
| Retired-source cleanup | 32 entries | 2,754,782 |
| Cancellation cleanup | 32 entries | 3,473,406 |
| Post-publication restricted deletion refusal | Target plus first 31 dependants | 6,849,884 |
| Post-publication accepted deletion | At most 32 rows per batch | 13,699,351 |

Counters include host reopen, schema construction, product and supplier work,
excluding transport decoding/encoding. The measured artifact SHA-256 is
`9c1064deeee28fda77cb7d680112d52264951956d3c2f29c5cf6df859f6e8a65`.
Both fixture endpoints are gated by `maintenance-faults`; inspection of the normal
record artifact confirms neither export is present. `make m3-maintenance-wasm`
also selects this test.

The 2026-11-20 rerun of `make m3-references` used Storage 0.78.7 and
fault-enabled Wasm SHA-256
`529984b6fd593925b58cfffed613be6e2b653a924543b32a77d8ac826f5a917a`.
The two refused batches issued zero stable writes and preserved every backing byte.

| Ordinary delete batch after publication | IC instructions |
| --- | ---: |
| Refused with the first reverse-index entry still live | 13,052,773 |
| Refused after skipping 31 staged removals | 13,298,805 |
| Accepted final 32-row batch, including the target | 28,046,233 |
| Maximum across all eight accepted batches | 41,471,561 |

These counters cover the complete fixture operation including reopen and batch
preparation. The refused batches address different row keys, so their difference
does not isolate index traversal cost.

This carries forward IcyDB's target-existence and final-batch deletion invariants
using the existing IC DB maintenance mechanism, without its general relationship
framework. Migration qualifies one entity with small Nat64 rows and one incoming
reference per row; post-publication deletion additionally checks 254 incoming
references on one target. Nested references, larger populations, arbitrary payload
sizes and allocation reuse remain outside this result. It introduces no product
API or durable state.

### Restricted delete phases against frozen IcyDB

On 2026-11-20 the installed IC DB fixture and frozen SQL-disabled IcyDB
`6d421e3` performed the same ten delete requests. Each started the deletion
sequence with 254 Nat64 rows (IDs 0 and 128 absent), an optional self-reference
to 255, a compound reference/ID index and a unique rank. Both refused the two
target deletions, then removed all rows in eight batches, upgrading after the
first accepted batch. The legacy harness checked the expected presence,
reference and rank for every ID after each call and verified the relation
constraint diagnostic. IC DB checked raw row/index entries, backing
preservation and zero supplier writes on refusal.

| Workload | Engine | Fixture setup | Open/session | Build | Commit | Whole call |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| First survivor live | IC DB | 0.36 | 0.30 | 0.02 | 12.37 | 13.05 |
| First survivor live | IcyDB | — | 0.53 | 0.29 | 13.80 | 14.65 |
| First 31 removed | IC DB | 0.36 | 0.30 | 0.02 | 12.64 | 13.32 |
| First 31 removed | IcyDB | — | 0.53 | 0.29 | 14.57 | 15.57 |
| Final 32 rows | IC DB | 0.36 | 0.33 | 0.02 | 27.33 | 28.05 |
| Final 32 rows | IcyDB | — | 0.68 | 0.28 | 39.35 | 40.40 |
| Eight accepted batches combined | IC DB | 3.00 | 2.22 | 0.19 | 291.64 | 297.07 |
| Eight accepted batches combined | IcyDB | — | 4.99 | 2.29 | 338.59 | 346.48 |

Units are millions of IC instructions inside the handler. Totals include
unattributed wrapper work and exclude transport encoding/decoding. IC DB setup
includes constructing both schemas and the transition, acquiring allocations
and arming fault instrumentation. Open measures target admission alone. IcyDB
uses its post-startup session accessor and binds the entity while constructing
typed delete intents. Its commit executes the trusted typed batch. The legacy
harness separately drove startup once after each accepted write, costing another
458.80M instructions combined. That includes readiness checks and journal work.
It is excluded from the timing table for both the individual calls and their sum.

The legacy host seeded the matching logical rows directly. IC DB reached them
through migration and repointing. Their B-tree histories, host schemas,
instrumentation and reopen paths differ. Neither the historical cost increase
nor its cause can be inferred from these two binaries. The [per-call counters](measurements/0.24.2-restricted-delete.csv)
record all ten requests. IC DB Wasm SHA-256 was
`3bab1a8746617a48d90b5ef194245fbf0e9dd2e88aed8fe1c55c6919001b16b5`;
legacy was `d9dd9d116236e33cd6e309d6944cf826b00264825c957df9f16e723190c797a1`.
The one-off compatibility harness, binaries and output were retained locally in
`qualification/target/evidence/restricted-delete-comparison/`. Routine legacy
qualification continues to select query comparisons. Run `make m3-references`
for the instrumented IC DB workload.

### Retained jobs during maintenance (0.18)

```sh
make m3-jobs
```

These focused Wasm tests combine the existing `aggregate-jobs` and maintenance
fixture features. The cancellation case starts running,
completed, cancelled and expiring sums over the six-row source, then freezes the
database. Both starting a job and accessing running/completed jobs must remain
closed across upgrades. These fixture adapters unwrap ordinary database admission,
so the `Maintenance` refusal appears as a message trap; complete backing must stay
unchanged.

An executable supporting only transition version two cannot cancel the active
version-one maintenance. It can still cancel a known-format job and remove expired
jobs one at a time through the separately owned job store. A cleanup no-op and
stale cancellation leave backing unchanged. Reinstalling the supported executable
permits maintenance cancellation; a trap after cancellation restores the gate.
Successful cancellation restores the unchanged source, allowing the original
running sum to continue from its checkpoint without double-counting. The completed
sum retains its exact result, and removed handles cannot affect a newly reused slot.

The test uses explicit synthetic host times for job expiry; PocketIC clock advances
only drive upgrades. It does not claim survival past expiry, access through a
closed source, compatibility with changed job formats, or job transfer at cutover.
`make m3-maintenance-wasm` includes this combination. No new durable state,
automatic cleanup, retry policy or migration/job coordinator is introduced.

A separate native cutover regression migrates one entity while copying another
unchanged. The unchanged entity has the same rows and numeric revision in the
published target. Its source cursor and both running/completed source jobs still
refuse with `InvalidCursor`/`InvalidJob`, without changing backing. Retired source
admission remains closed, while independent job cancellation/expiry cleanup and
a fresh target job succeed after reopening. This tests the existing whole-database
schema/incarnation binding; it does not provide job transfer. Run just this
regression with:

```sh
cargo test --locked -p ic-db --test schema_copy publication_refuses_source_cursors_and_jobs_for_an_unchanged_entity -- --exact
```

The second `make m3-jobs` Wasm case carries that boundary through real upgrades.
It reuses the whole-database fixture: two unchanged mapping rows reference two
entries whose amount type widens. A private feature-gated endpoint starts/resumes
mapping counts and reads cursors against explicitly selected source/target memory.
Copying still requires a separate exhaustion call after each full page. Publication
is first trapped and checked against complete stable backing, then committed.
Upgrades during copying, after publication and after cleanup retain old-position
refusal, source closure and independent cleanup. A fresh target count completes
with two rows at the same numeric revision; removed handles cannot cancel it.
Both Wasm cases pass. No product code, durable representation, automatic routing
or new allocation is added; this small fixture is not a capacity measurement.

### Historical M0 maintenance probe

Run `make m0-maintenance` after setup. Cargo builds four executable variants from
one small fixture: source A, target B, B-prime with a different transformation
identity, and a target whose upgrade hook deliberately traps. Artifact messages
select each Wasm before it is copied into ignored build evidence; no internal
Cargo artifact path is assumed. The native driver tests these and the CLI.

Six source rows use scalar values. B writes a 16-byte row containing a normalized
value and its original value, and builds a unique normalized-value index. Copy
and cleanup process at most two rows per message; complete validation is bounded
by this six-row fixture. Durable state contains format, phase, transformation,
target format, copy position and the retired allocation slot. Tests establish:

- Traps restore chunk rows/index/progress, cutover and cleanup byte-for-byte.
- Source A refuses ordinary access while frozen; B-prime cannot resume B's work.
- Old values 11 and 12 collide in different chunks under the new unique rule;
  publication refuses and cancellation preserves the source.
- Cancellation cleans target rows/indexes, but source service requires A again.
- Target B reopens after cutover; A refuses even while source allocations remain.
- Missing/unsupported manifest identity is refused intact; a trapped upgrade
  preserves both the previous executable and stable memory.

Logical source cleanup leaves physical allocation at 50 pages. All four allocations
are predeclared for this fixed experiment. A subsequent capacity-only control
resets the fully cleaned source slot using IC Storage's `StableBTreeMap::reset`,
then copies the live target into six candidate rows, two per call. It tries row
widths 8 KiB, 96 KiB, 96 KiB and 8 KiB: larger rows must force physical growth;
equal/smaller repeats must reuse the same capacity. Observed physical pages are
50/58/58/58; slot logical pages are 2/13/13/13, with 64 KiB per page. Physical
allocation does not shrink when the candidate becomes smaller. Each reset and copy chunk is
trapped before retry, with byte-for-byte backing comparison. Reset before source
retirement or during copying refuses; same-code upgrade resumes partial copying.
The driver checks all candidate bytes in bounded pieces and the complete live
index, while original target queries remain intact.

This adds three probe control entries (state, position, width) in the existing
control allocation, no new allocation or dependency. It changes the retired
slot's codec from scalar to byte-vector records, not the published schema. It
does not publish any candidate, alternate live roles, prove transfer to a fresh
allocation, or qualify arbitrary collection types, exhaustion or production
validation/cleanup bounds. Full repeated-migration lifecycle qualification remains
open. The transformation is synthetic; full coverage belongs to the delivered engine.

## Installed console

The 0.20 schema JSON check runs the installed-layout CLI against the existing
records Wasm. It parses complete stdout, compares selected/full schema facts,
checks optional text bounds and reverse-reference indexes, includes a recursive
named type once, excludes unrelated types, and checks empty stdout on unknown
entity refusal. The default table command remains covered. JSON is native CLI
presentation only; schema authority, tuple transport and product codecs are
unchanged.

```sh
make m1-records-artifact
IC_DB_M1_RECORDS_WASM="$PWD/qualification/target/evidence/m1/records.wasm" \
  bash scripts/with-pocketic.sh cargo test \
    --locked \
    -p ic-db-cli --test console \
    console_schema_json_is_complete_selected_and_pipeable -- --exact
```

Per-call CLI statistics use PocketIC's canister balance before/after each query
or update and a monotonic host timer around that call only. No extra update or
tick is executed to manufacture a query cost. These are local call latency and
observed charges, not production latency or IC instruction measurements. JSON
tests require statistics on stderr; normal commands place them after results.
The installed migration demo checks this ordering and
schema/status/count/query labels, per-resume aggregate reporting, cleanup and
migration updates, two decimal places for time and positive measured update
charges. Unit checks cover exact large-integer deltas, rounding and explicit
balance-increase reporting instead of saturating to zero.

The terminal regression in `make m3-cli` runs the installed-layout binary through
the host's `script` utility and the real prepared launcher. It waits for each
prompt before sending another command, and requires counts plus their statistics
without closing stdin. Blank lines, parse-error recovery and prompt-free `quit`
are covered. This caught the separate launcher child group being suspended by
SIGTTIN when it inherited the foreground terminal. The foreground CLI now forwards
terminal input through a pipe and retains interactive prompting in the child;
Testkit still owns server and child cleanup. Linux execution passes; the macOS
`script` invocation is supplied but awaits native qualification.
The earlier launcher used `--idle-ttl 86400` for the console. Since Testkit 0.109.0,
the selected launcher instead imposes a one-hour total command budget for console and test launches.
The explicitly selected idle regression
waits 90 seconds without server requests, then exercises queries and normal quit:

```sh
IC_DB_M1_RECORDS_WASM="$PWD/qualification/target/evidence/m2/console.wasm" \
  cargo test --locked \
    -p ic-db-cli --test console_terminal \
    terminal_survives_pocketic_default_idle_timeout -- --ignored --exact
```

This long check is excluded from routine CLI tests. A fresh console must not
inherit the server's 60-second test-oriented idle shutdown; no heartbeat changes
call counts, canister state or cycle statistics.
Linux execution passed on 2026-11-16: 90 seconds with no requests, followed by
the terminal command/history checks and successful quit (94.21 seconds total).
The same terminal regression now sends actual ↑/↓, cursor/delete and Ctrl-C
sequences. It checks recalled results, draft restoration, editing, cancellation
and refusal of multiline bracketed paste without executing a prefix. Rustyline
owns line editing and session history; the foreground relay renders each result
before requesting another line. Piped and single-command JSON modes bypass it.

`make db` builds and installs the release binary at `~/.local/bin/db` and the M1
host at `~/.local/share/ic-db/m1/records.wasm`; it does not start PocketIC or the
console. `DB_INSTALL_PREFIX` overrides `~/.local`. Fault-injection maintenance
variants are not built for the console. Cargo artifact records select both
build outputs. Keep the installation's `bin` directory on `PATH`.

Run `db` to open a fresh temporary local record database. Commands are `schema`,
`status`, `query [Entry|Document|DecimalRow]`, `aggregate ENTITY`, `migration-demo`,
`help` and `quit`.
`migration-demo` creates separate source/target allocations for a six-row `Item`
transformation. The console feature carries its source and target declarations;
product manifests own all progress. After copying two rows, the CLI upgrades the
local canister with the same executable and resumes. It finishes bounded copying,
validation, publication and retired cleanup, then reads the new label index.
The command runs once per console session; it leaves the ordinary query fixture
unchanged. It has no fault controls or deployed-canister access.
`make m3-cli` selects the installed-command check and a Wasm test of wrong-phase
refusals, exact copy progress across upgrade, validation before publication,
source closure, repeated cleanup and target reopen. Refusals compare complete
backing, including allocator metadata. This demonstrates the existing contract;
it does not add migration capabilities or replace the larger M3 probes.
Entry is the default for `query`; `aggregate` requires an explicit entity.
Queries use the fluent product engine. Entry supports `--min` and `--category`;
Document supports `--entry-id`. `--order-by FIELD[,FIELD]` selects a proven complete
order or a bounded complete sort, `--desc` reverses it, and `--select id` or `--select id,amount` uses typed
projection (the latter is Entry-only). Full entities are the default result.
For example, `db query Entry --order-by amount --desc --limit 2 --select id,amount`
scans all six entries and returns IDs 6 and 5 with no continuation. Complete sorting
retains the best requested 1–32 matches and refuses work/state/output exhaustion
and `--after`. The Wasm sorting witness scans 512 candidates, selects the best
one or 32 with mixed directions, and repeats across upgrade. Native full-sort
oracles also exercise primary ties, identity DISTINCT and capacity recovery as
losing rows are replaced. On the 0.27.7 worktree, all 512 candidates fit a work budget of 512. A budget of
511 refuses. The mixed-direction top-32 projection used 9,201,250 IC instructions
before upgrade and 9,195,876 after upgrade. Non-identity sorted DISTINCT retains the best requested distinct tuples.
`make m2-queries` includes its Wasm console-boundary check for
global selection, limits, unchanged backing and indexed cursors across upgrade;
no fixture endpoint or client sorting engine is added.
Per-field directions use `--order-by category:asc,amount:desc`; the six-row fixture
returns IDs 6, 4 and 2 with `--limit 3 --select id,amount`. `--desc` reverses this
entire order. The same Wasm check covers mixed sorting and explicit descending
primary cursors across upgrade, and the installed-console test covers the syntax.
Native query tests compare optional text (including NUL and equal labels) against
independent Rust ordering, exercise equality-fixed index proofs and byte retries,
and retain all work/row/state/output limits. These checks establish correctness,
not performance parity for the added direction capability.
Sorted DISTINCT can use `db query Entry --order-by category:desc --select category --distinct --limit 1`:
the six matching rows become two sorted categories before selecting category 1.
Non-identity projections require all varying projected fields to lead the explicit order. Fields fixed by a mandatory literal equality can be omitted or interleaved. Native tuple/text oracles and Wasm upgrade checks cover duplicate removal
before limits, hidden-order refusal and complete-input work bounds. The Wasm
witness reduces 511 rows to two categories across upgrade, accepts exactly
32 distinct categories and selects category 32 once a 33rd value is present.
Native mixed-direction tuple oracles exercise 64 distinct values twice in both directions. This reuses the sorter, not the
unordered DISTINCT set or a new replay mechanism.
DecimalRow also supports `--select value` and `--select maybe`, including sorted
DISTINCT; its default console population is empty. The sorting Wasm test seeds
eight rows with scale aliases, zero, signed fractions and both fixed-scale i128
extremes. Both directions retain exact values across upgrade: six distinct
required decimals fit exactly 102 output bytes, while 101 bytes refuses; eight
candidates require a work allowance of nine to observe exhaustion. Eight absent
optional values collapse to one byte without using the sparse index. Native
integer-cent oracles also check optional mixed-direction ordering, primary ties,
grouping agreement and equality filters. Refusals and successful reads preserve
complete backing. These are correctness bounds, not a new performance claim.
Entry also supports `--select category`; combine it with
`--order-by category --distinct` for the ordered-DISTINCT path. `--category` is
supported; `--min` varies within a category and refuses with this projection.
Full entities and ID projections are inherently unique.
`--select count` counts matching rows; Entry also supports `--select category,count`.
`--select count:FIELD` counts present field values (for example, Document's `note`).
Entry supports `--select distinct-count:category` and `--select category,count:FIELD`.
Entry also supports `--select min:amount` / `max:amount`; Document supports
`min:note` / `max:note` and `min:priority` / `max:priority`. No present operand
produces zero output rows; present zero produces one result row.
Prefix those extrema with `category,` for Entry or `entry_id,` for Document to
group the results. An all-absent group stays visible with `—` as its value.
DecimalRow has three CLI-seeded samples (1.25, 2.50, -0.75), all in zone `true`.
`count:value` and `distinct-count:value` both return 3. `count:maybe` returns
0 while `distinct-count:maybe` returns 1; prefix with `zone,` for grouped counts.
Its `min:value` is -0.75 and `max:value` is 2.5; prefix either with `zone,`
for grouped results. Optional `min:maybe`/`max:maybe` return no scalar row,
while grouped extrema retain the all-absent group. Decimal extrema use exact
scale-2 operands for group bounds in both synchronous and retained CLI modes.
`sum:value` totals 3; `zone,sum:value` groups that total. `sum:maybe` is absent,
while `zone,sum:maybe` retains the all-absent group. Decimal sums preserve scale 2.
These are fixed typed projections and direct fluent terminals in the private
adapter; field presence uses the ordinary schema admission.
For synchronous `query` aggregates, `--limit` selects completed groups and no
continuation is returned.
They refuse `--after`, `--distinct`, explicit ordering and execution that reaches
`--work` before observing completion; an exact-boundary scan can also refuse.
The separate `aggregate` command follows retained progress and completed-page
continuations as described in the retained CLI qualification above.
For `query`, `--limit` defaults to 3 output rows and `--work` to 128 candidates.
The local fixture supplies its 4096-byte output allowance automatically. An empty page may still continue.
The CLI prints a hexadecimal next cursor or `none`; copy it to `--after` with the
same entity, filters, order and projection. Numeric after-ID syntax is retired.
A full final page may need one last empty call. Both schema information
and records come from the running fixture's query controls. Schema responses carry
structured field/index descriptions; only the native CLI depends on `ic-host-text`
and renders bordered tables. Full storage identities live in `db status`.

Use `db query Entry --category 1 --order-by id --desc` for one command, or pipe
newline commands to `db`. `make m2-cli` checks piped/one-shot use, cursor reuse and
query-shape refusals, projected bytes, work-exhausted pages, all three entities and help.
The old post-page-filter fixture endpoint is removed; mutation/growth probes now
read through the fluent witness. CLI qualification uses the transport version
selected in `qualification/Cargo.lock`; product dependencies and persisted bytes
remain independent of Wire.
`db --help` needs no running server. The installed binary locates the fixture
relative to itself and works outside the repository directory. Testkit's prepared
server is still tied to the build checkout; run `make m0-setup` there before use.
Invalid commands/options fail scripts with a nonzero status;
interactive mistakes return to the prompt. The console never evaluates SQL or
shell commands. `quit` or EOF closes the Testkit-owned instance. Local fixture
endpoints are qualification controls, not a shipped Canic adapter or a new public
dynamic-query API; there is no remote connection or durable CLI session.

### Blob query contract (0.21.0)

A follow-up PocketIC measurement after 0.26.5 used the records measurement
canister with one `BinaryObject` whose optional Blob held 32 zero bytes.
Selecting the optional field through `measured_query` took 296,231 instructions
before the scalar presence change and 291,180 after for `filter_present`
(one row). The same projection with `filter_absent` took 274,279 and 269,031
instructions (zero rows). Both calls preserved stable memory. Measurement Wasm
grew by one byte. These figures cover this one-row fixture.

Focused native checks:

```sh
cargo test --locked -p ic-db --test queries --test key_bounds
cargo test --locked -p ic-db-macros --lib
```

The Blob cases in `crates/ic-db/tests/query_cases/blobs.rs` compare scans, indexed
ranges/pages, projected DISTINCT, groups and extrema with ordinary Rust byte
vectors and ordered collections. Values cover duplicate/empty payloads, zero
escaping, proper prefixes and bytes that are not UTF-8. Optional Blob indexes
preserve absence separately from empty values; unique replacement/deletion
removes old entries. Overlong encoded keys and duplicate unique values refuse
without changing backing. Literal malformed keys exercise the integrity boundary.
Existing Text key-bound tests protect the shared encoder's old behavior.

The [retained-value witness](#retained-variable-sized-values-0210) checks a Blob
winner across a real Wasm upgrade and an output refusal/retry. This small probe
establishes checkpoint ownership, not exhaustive Blob workload qualification.
The local CLI accepts `0x`-prefixed payload bounds and renders Blob values as hex.
Retained Blob commands use the same job endpoints as other fixture entities;
0.22 adds inclusive payload bounds through the same fluent predicates as
synchronous queries. There is no matched legacy benchmark.
The frozen IcyDB ordered-key implementation rejects Blob keys; this increment
extends IC DB's existing terminated-byte encoder and shared execution paths.

`make m2-cli` selects parser/display qualification and `console_text`'s Blob
boundary case. The latter replaces the existing BinaryObject fixture with empty,
zero-byte and non-UTF-8 values, reopens through real upgrades, and checks literal
hex results for projections/extrema/groups. Absent optional bytes differ from
present empty bytes. Whole backing snapshots verify read/refusal preservation;
an oversized direct operand exercises server admission independently of Clap.
The installed-console witness also checks payload bounds, DISTINCT, ordering,
counts and one call-accounting footer per command. These are fixture checks,
not production endpoint qualification.

`console_aggregates` also checks all ten retained Blob selectors with absent,
empty and non-UTF-8 inputs. Three upgrades preserve ten simultaneous jobs each;
thirty completions/cancellations reuse the 16-slot store. A changed selector and
an insufficient output budget refuse intact; retry completes. A source write
invalidates an unfinished result. The console witness checks that accumulation
shows no result table, then verifies start/resume/cancel accounting and cleanup.
The independent oracles are literal byte vectors and display strings. This
preserves IcyDB's selected-value ownership/null lessons through durable jobs;
no legacy reducer or dynamic value hierarchy is copied.

Checked 2026-11-17 with console Wasm SHA-256
`acb67e37c4e3f03eced5bed095221efd30e1e3d49df2936c501f25c5063ad8b4`.
Local receipts are `target/evidence/m2/console-values.log` and
`target/evidence/m2/console-blob-cli.log`.
The earlier `target/evidence/m2/console-callers.log` requalified five existing
query/sorting callers after the private request change, with console SHA-256
`bee63c173b5b7f7c1362502ddacc12e28291d87e83f9c779d508b5fff58cfdd1`.
Retained Blob commands do not change that request. Parser unit tests,
driver/canister Clippy, formatting and local documentation links also pass.

The 0.22 increment extends that witness with seven inclusive payload-range cases:
empty bytes, proper prefixes, non-UTF-8 bytes and contradictory bounds.
Each consumes one candidate before an upgrade, refuses changed or oversized
resume operands without altering backing, then completes with the exact count.
Wrong-entity bounds refuse before creating a job. The CLI witness covers filtered
counts, extrema and groups, including empty results and start/resume/cancel
accounting. Optional Blob grouping and projected DISTINCT counts are also exposed
through synchronous and retained selectors. Thirteen simultaneous jobs per
dataset retain absence, empty bytes and non-UTF-8 values across upgrades; 39
completions/cancellations reuse the existing 16 slots. Native multi-row checks use
an independent `BTreeMap<Option<Vec<u8>>, u64>` oracle, including duplicate values
and a zero present-field count for the absent group.
That optional/range increment changes the private retained request with its
callers; the later prefix increment below extends both console requests.
The durable job format remains unchanged.

Checked 2026-11-17 with console Wasm SHA-256
`aef602cf1b9d6636059e9da3755a2093820509eb0b69978c2ed604e126841748`:
`target/evidence/m2/console-optional-blobs.log` (two retained aggregate tests and
three text/Blob query tests) and
`target/evidence/m2/console-optional-cli-retry.log` (CLI integration). The CLI
test's table reader now recognizes an absent first-column value instead of
discarding that row; the original failure log is retained alongside the retry.
The focused native Blob oracle, driver/canister Clippy and formatting also pass.
These use the
pre-existing qualification lock selection of Platform Runtime 0.23.16 and
Host Artifacts 0.80.3; this increment did not resolve or update dependencies.

The focused native retained-Blob check uses 64 rows: 24 initial nonmatches,
followed by 40 rows with six duplicate byte keys (empty, zeroes, proper prefixes
and non-UTF-8). Work budgets 1 and 7 produce the same exact DISTINCT count and
group selection after reopening both stores on every advance/page. Primary
scanning examines 64 candidates; explicit indexed filtering examines 40.
An independent Rust map supplies counts, aggregate-order ties and the selected
top three groups. Replay leaves backing unchanged; a too-small completed-page
allowance refuses intact and the same continuation then succeeds. This is
native persistence evidence, not a new IC instruction or Wasm-upgrade claim.

```sh
cargo test --locked -p ic-db --test jobs retained_blob_groups_and_distinct_merge_across_sparse_reopens_and_pages
```

A second native retained check mixes 24 optional Blob rows, including repeated
absent, empty, zero-byte and non-UTF-8 values. Two-candidate chunks reopen both
stores before each advance, on primary and optional-index paths. An independent
map establishes four DISTINCT keys and present-field counts: absent zero, empty
eight, and four each for zero-byte and non-UTF-8 keys. No aggregate result is
returned until completion. This adds no engine or durable-format change.

```sh
cargo test --locked -p ic-db --test jobs retained_optional_blob_groups_preserve_absence_across_chunks
```

Pending fluent Blob prefix qualification compares `StartsWith` with Rust slice
prefix matching for every one-byte prefix, empty and multi-byte prefixes, and an
oversized index-seek operand that must remain a residual filter. Required and
optional fields, primary/index paths, both directions and small pages preserve
exact rows; eligible index seeks examine only matches. Completed group extrema
share the same predicate. A retained count reopens after an incomplete step,
refuses a changed prefix without changing backing, then completes with the
original input. These native checks establish engine behavior independently of
the console transport and do not establish Wasm performance.

```sh
cargo test --locked -p ic-db --test queries blob_prefixes_match_raw_bytes_on_scans_indexes_and_sparse_pages
cargo test --locked -p ic-db --test jobs retained_blob_prefix_binding_survives_reopen
```

The console exposes `--payload-prefix HEX` for `query BinaryObject` and
`aggregate BinaryObject`, using the existing bounded hex parser and one shared
predicate builder with the inclusive range flags. The private query/retained
tuples now carry the optional prefix; all callers change together. No application
protocol, durable representation or new executor is introduced.

Checked 2026-11-17 with console Wasm SHA-256
`3703ff816393985e49faa48b2423c6ef29b563e070eb138211b76c8ef012d32f`:
`target/evidence/m2/console-blob-prefix.log` covers parser checks, three console
query tests and two retained aggregate tests. Prefixes exercise empty/zero/non-UTF-8
bytes and combined bounds. Retained calls upgrade after an incomplete step,
refuse changed/oversized prefixes with unchanged backing, then complete and cancel.
`target/evidence/m2/console-blob-prefix-cli.log` checks actual CLI commands,
including 25 Blob aggregate cases and per-call reporting.
`target/evidence/m2/console-blob-prefix-callers.log` requalifies both sorting
callers, existence, sparse pages, Decimal aggregates and indexed Text prefixes.
Native/Wasm Clippy and formatting pass. These establish behavior in the selected
fixture; they are not a matched performance comparison or deployed application proof.

### Blob prefix composition (0.22)

Native checks extend prefix coverage to optional Blob DISTINCT projections and
distinct counts on primary and index paths, with independent raw-byte set results.
Retained grouped min/max use nine rows: the input range excludes one sentinel,
late winners enter/leave a zero-byte prefix, completed winners sort descending,
and a two-group limit spans two one-group output pages. Both stores reopen after
each one-candidate advance and each output page. Changing the prefix refuses
without changing backing. Primary reads examine eight candidates; the secondary
path examines nine, including the residual nonmatch. Empty values, non-UTF-8 bytes
and equal-winner key ordering are included.

```sh
cargo test --locked -p ic-db --test queries blob_prefixes_match_raw_bytes
cargo test --locked -p ic-db --test jobs retained_blob_group_prefix_selection
```

This checks the existing shared executor and finalization contract; no product
code, durable state or format changes are needed. It adds native persistence
evidence, not Wasm-upgrade or performance claims.

### Blob suffix matching (0.22)

`Comparison::EndsWith` uses the shared comparator for Text and Blob. Native
raw-slice oracles check every one-byte suffix, empty/multibyte suffixes, embedded
zeroes, non-UTF-8 bytes and a 600-byte nonmatch. Required/optional fields, primary
and secondary traversals, both directions and sparse pages agree with Rust
`ends_with`. All input candidates remain charged: suffixes do not seek an index
range. A suffix beginning with `FF` cannot start inside the escape for zero.
Completed group extrema use the same boundary rule. Retained counts reopen after
an incomplete chunk, refuse a changed suffix without changing backing, then
finish with the exact count and cancel normally.

```sh
cargo test --locked -p ic-db --test queries blob_suffixes
cargo test --locked -p ic-db --test jobs retained_blob_suffix
```

No durable/schema change or additional execution path is introduced. These are
native checks for the 0.22 release; the subsequent CLI witness below adds Wasm
qualification. No performance comparison is claimed. The later Blob substring checks use
the same sparse-page oracle with raw slice windows and cover overlapping
escape-boundary matches, group extrema and retained count after reopen.

### Blob suffix console (pending)

`--payload-suffix HEX` selects the same residual predicate in synchronous and
retained fixture queries. Raw-slice oracles exercise empty, zero and non-UTF-8
payloads after upgrade, including the escaped-zero/`FF` false-match boundary.
Retained counts combine suffix, prefix and range filters; changing or oversizing
the suffix during resume refuses without changing backing. Input work still
requires completion before a count is returned, including count zero.

The focused Blob parser/console/retained checks and actual interactive CLI check
pass with console Wasm SHA-256
`4d75dbd41fb8edc70a6457d4e748c4d83f6955d646f00cfc661564935969b097`.
This changes the paired private fixture request shape, not the product engine,
schema, stored jobs or Canic's production inspection contract.

### Literal Blob defaults (0.22)

Rust byte literals extend the existing omission-aware insert path. Native checks
cover exact encoded bytes, wrong-type/oversized metadata, compile-time literal
refusal, explicit absence versus empty bytes, default uniqueness conflicts,
replacement/reopen preservation and changed-default schema refusal. Existing
integer/Text default checks continue to pass. The host's existing hex formatter
is shared by query results and schema default descriptions.

The installed `DefaultRow` witness adds empty and non-UTF-8 Blob defaults. It
checks omitted/explicit values, oversized refusal, whole-message rollback,
replacement without default reapplication and unchanged-schema upgrade.
Checked 2026-11-17 using console Wasm SHA-256
`77dbd7351e4742c4a0dcff287fceca353c21a4e721e446d36204f71dc0646093`;
receipt: `target/evidence/m2/blob-defaults.log`. This changes the private fixture
schema and default endpoint reply together, not existing application contracts
or the database codec. Adding/changing an authored default still changes its
schema identity. Macro/library and affected native/Wasm caller Clippy pass.

```sh
cargo test --locked -p ic-db --test defaults
make db
db schema DefaultRow
```

### Remote inspection ownership

Canic owns the `canic db inspect` command and its signed HTTP and installed-canister tests. The application-specific `db witness-list` client was retired. The local console and the mixed lifecycle workload continue to exercise IC DB query semantics.

### Ordered Document prefix listing (0.23.4 worktree)

The PocketIC probe lists published documents whose titles start with
`special-`, projecting IDs two at a time. Among 260 documents, three match.
Two matching titles tie across the page boundary. The data also includes an
unpublished prefix match and published titles on both sides of the range.

| Traversal | Page 1 fetched / instructions | Page 2 fetched / instructions | Total instructions |
| --- | ---: | ---: | ---: |
| Default primary order | 258 / 4,264,296 | 2 / 582,045 | 4,846,341 |
| Title order via `(published, title)` | 2 / 999,428 | 1 / 833,248 | 1,832,676 |

Both requests used the same filters, 512-candidate budget and output shape.
Primary order coincides with title/ID order for these three matches. Both
returned IDs 257 and 258, then 259. The second indexed page cost more than the
primary continuation on this fixture. The overall saving came from avoiding
the long first scan. Instructions cover open, admission, traversal and result
formatting inside the measurement endpoint. Wasm SHA-256
`9500efde1f2f027b144ff282be2d0fbdae001e8e05c7e771c3339baaa0db536e`.

Reusing the primary-key position resolved during admission and resolving each
index component field once during row validation gave the following matched rerun.
The same page assertions passed, including both owner fetches on the first
indexed page and one on the continuation.

| Traversal | Page 1 instructions | Page 2 instructions | Two-page change |
| --- | ---: | ---: | ---: |
| Default primary order | 4,166,815 | 581,340 | −2.03% |
| Title order via `(published, title)` | 989,279 | 828,203 | −0.83% |

Rerun Wasm SHA-256
`95f441339f33db636a7ba66df4c42ade54a450991764194414ef0b548b45d963`.

A second fixture build added five single-field, non-unique Document indexes
(`score`, `note`, `previous_score`, `priority`, `entry_id`) after the three
existing declarations. The same probe against fresh backing returned identical
IDs, cursor boundaries and candidate/fetch counts.

| Traversal, both pages | Three indexes | Eight indexes |
| --- | ---: | ---: |
| Default primary order | 4,748,155 | 5,186,135 |
| Title order via `(published, title)` | 1,817,482 | 2,113,443 |

These are whole-call instruction counts. Additional declarations and stored
entries also affect open/admission and physical map layout. The difference
does not isolate key reconstruction. To repeat, add the five declarations to
the qualification schema in a disposable checkout, then run the same commands
below. Eight-index Wasm SHA-256
`326417746c59d9a0f3007806d855f037ed01d6d2f795b377f7b36054e80c2584`.

Comparing the visited key in place retained every page assertion. Both
fixtures used the same component framing checks and 512-byte key bound.

| Two-page traversal | Three indexes, before → after | Eight indexes, before → after |
| --- | ---: | ---: |
| Default primary order | 4,748,155 → 4,751,337 | 5,186,135 → 5,189,317 |
| Title order via `(published, title)` | 1,817,482 → 1,797,750 | 2,113,443 → 2,053,352 |

The indexed reads saved 1.09% and 2.84% respectively. The primary control
increased by 3,182 instructions in each build (under 0.07%). These totals
cover two query calls; write costs were not measured in this comparison.
Wasm SHA-256 was `4c02ba76ef91fd6cfe13651653d449f5a6970640636bf44d8672916af476c234`
for three indexes and `efd4826849f3d448788c0c5f6a2fe13dd4b1a92e96a87af4d0897d8fbed9f365`
for eight.

```sh
make m2-sort-costs-artifact
IC_DB_M1_RECORDS_WASM="$PWD/qualification/target/evidence/m2/sort-costs.wasm" \
  bash scripts/with-pocketic.sh cargo test --manifest-path qualification/Cargo.toml \
  --locked -p ic-db-m0-rollback-driver --test console_aggregates \
  literal_text_scan_cost -- --ignored --nocapture
```

#### Write cost of visited-index validation

The existing `write_envelope` probe ran on fresh PocketIC instances against the
same pre-change and post-change eight-index fixture binaries identified above
(SHA-256 prefixes `32641774` and `efd48268`). This workload uses `EnvelopeRow`,
which has eight indexes in both binaries. Each successful call operates on 32
rows. Instructions include database open, batch construction and commit.
Cycles are the canister balance change across the whole update call.

| Operation | Instructions before | Instructions after | Cycles before | Cycles after |
| --- | ---: | ---: | ---: | ---: |
| Insert | 144,470,624 | 144,470,031 | 151,483,083 | 151,482,490 |
| Identical replacement | 25,150,445 | 25,149,712 | 32,162,762 | 32,162,029 |
| Changed replacement | 329,113,557 | 329,112,056 | 336,125,991 | 336,124,490 |
| Delete after upgrade | 190,807,052 | 190,806,389 | 197,820,137 | 197,819,474 |

Successful write instruction costs differed by less than 0.003%. The 33-row
and oversized-row refusals each used 35 additional instructions and 35 additional
cycles. Each of the eight typed index-prefix reads returned the same 32 IDs and
revision, with instruction reductions ranging from 4.26% to 4.87%. Both runs
passed the independent raw row/index checks and verified byte-for-byte backing
preservation after refusal, identical replacement, a post-commit trap and upgrade.

Run the following against each retained Wasm binary with
`IC_DB_M1_RECORDS_WASM` set to its path:

```sh
bash scripts/with-pocketic.sh cargo test --manifest-path qualification/Cargo.toml \
  --locked -p ic-db-m0-rollback-driver --test write_envelope -- --nocapture
```

### Float64 sums across upgrade

Run `make m2-float64-sum` for exact arithmetic and installed fluent jobs. The
fixture writes 160 records in five batches across 32 text groups. Each group
receives two maximum finite Float64 values, a distinct subnormal, then two
negative maximum values. Scalar and grouped jobs save progress before
cancellation; a stopped canister upgrade reopens the actual database and job
store. All 32 grouped results preserve their distinct subnormal, and scalar
sum returns 528 units of the smallest subnormal. Resuming a scalar handle as
a grouped query refuses. The same two-byte-key fixture resumes Float64 averages
after upgrade. The scalar mean rounds 528 / 160 to three subnormal units,
and each group rounds its own total divided by five. The fixture also checks
the same sums and averages in Float32 subnormal units across upgrade.

The Float64 grouped summary requires five present values per group and saves a
checkpoint after 96 of 160 rows, when each group has only three. An
upgrade to the same Wasm preserves the retry sequence and examined count.
The job then completes, returns seven groups, and upgrades again. The saved
output cursor retrieves the other 25 groups. All five pages match independent
integer expectations for count, sum bits and rounded average bits, ordered by
descending rounded average with ascending label ties across pages.
With a query limit of 12, the first page ends inside a tie and the second
ends inside another tie at the query cutoff. After upgrading between pages,
the saved cursor returns the remaining five winners and ends the enumeration.
After each upgrade, resuming with the other query limit (12 or 32) returns
`InvalidJob` and preserves stable memory byte for byte. The original request
can then replay the scan checkpoint or continue from the saved page cursor.
The driver also resumes that seven-row boundary with a one-row page, then
requests up to 32 rows from the new cursor. Both calls keep the completed
sequence and examined count. Replaying the original cursor with seven-row
pages yields the same ranked suffix.

The write-contention case starts a Float32 scalar average and then a grouped
average. Each scans 16 candidates and replays its checkpoint before the next
32-row insert commits. Each then reports invalidation on both resume and retry.
A previously completed average over the first 32 rows still returns the maximum
finite Float32 after all writes and an upgrade. A fresh scalar job on the final
160 rows scans five 32-candidate steps, observes exhaustion on the sixth call,
and returns three subnormal units. This is a deterministic interleaving test;
completion rates under sustained application traffic remain unmeasured.

At two-byte group keys all groups fit. At 256-byte keys the attempt to grow a
16-group checkpoint past the 16 KiB frame limit returns `Limit`; the test
compares the complete stable backing before and after. A one-candidate retry
advances the same job from 16 to 17 examined rows. Resource refusal does not
promise that all 32 wide groups can eventually fit.

The earlier arithmetic-only installation measured 133,696 and 132,736 IC
instructions in two 512-addition loops. Those measurements excluded query
scanning, storage, rounding and job encoding. They are not end-to-end query costs.

### Installed atomic delete costs

The maintained benchmark models a one-way reference using Document.entry_id
pointing to Entry. Every seeded document references entry 1, and no entity
references Document. The update receives known child keys and queues the
parent deletion first when requested. Documents have three secondary indexes.

| Before adjacent index reads, experimental 256-delete commit | Parent primary-row gets | Target-existence gets | Reverse-index seeks | Matching entries visited | Child secondary-index gets | Commit instructions |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 255 children and parent | 1 | 0 | 1 | 255 | 765 | 326,484,358 |
| 256 children, keep parent | 0 | 0 | 0 | 0 | 768 | 328,961,232 |

A disposable instrumented Wasm asserted the operation counts. Instructions
come from a separate build without counters. The row get counts preparation;
the later physical removal by primary key is separate. Each child index entry
is verified before removal. The heavier Document fixture differs in both row
shape and index fan-out from the historical reciprocal-reference fixture below.

The engine now tries a bounded iterator per ordinary secondary index while
preparing consecutive deletes from an entity. It compares the entire physical
key and owner. A mismatch switches that slot to exact point reads. List-reference
entries continue to use point reads. All iterators are released before publication.
Matched builds below changed only this preparation logic. The interleaved fixture
alternates indexed field values across IDs, so neighbors in the batch usually
occupy different parts of all three indexes.

| Children + parent | Delete order / index layout | Before commit instructions | After commit instructions | After whole-update cycles |
| --- | --- | ---: | ---: | ---: |
| 31 + 1 | Ascending, adjacent | 33,534,737 | 28,480,809 | 35,832,992 |
| 31 + 1 | Descending, adjacent | 33,000,957 | 27,989,873 | 35,342,058 |
| 31 + 1 | Ascending, interleaved | 33,872,126 | 33,935,699 | 41,288,987 |
| 255 + 1 | Ascending, adjacent | 326,484,358 | 263,534,834 | 271,318,356 |
| 255 + 1 | Descending, adjacent | 316,366,772 | 253,113,199 | 260,896,766 |
| 255 + 1 | Ascending, interleaved | 325,322,131 | 325,204,072 | 332,980,379 |

The expanded measurement Wasm grew by 840 uncompressed bytes. At 32 mutations
the interleaved control cost an additional 0.19% commit instructions. The normal
build in that comparison retained the 32-mutation cap. The native corruption test verifies both
a mismatched owner and a missing secondary key refuse before any backing change.

Two disposable probes profiled the ascending, adjacent one-way fixture after
index iterator reuse. One bracketed each physical DefaultMemoryImpl call,
subtracting a pair of consecutive instruction-counter reads per sample. Another
used the ordinary backing and bracketed map operations at commit call sites.
Percentages use the corresponding uninstrumented commit above. The estimates
overlap because map operations call the physical backing.

| Children + parent | Raw stable reads (calls / bytes) | Raw stable writes (calls / bytes) | Estimated read + write instructions | Map removal instructions |
| --- | ---: | ---: | ---: | ---: |
| 31 + 1 | 11,657 / 125,177 | 7,850 / 96,917 | 0.946M (3.3%) | 21.86M (76.8%) |
| 255 + 1 | 114,354 / 1,255,665 | 60,505 / 762,613 | 8.269M (3.1%) | 198.72M (75.4%) |

Neither commit issued a physical size or grow call. For 255 children, raw reads
accounted for an estimated 5.189M instructions and writes 3.079M. The 1,022
physical map removals include one primary row and three index entries per child,
plus the parent's row and index. Other measured intervals took 25.21M for old
row reads, 8.31M for secondary-index reads, 5.49M for final reference validation
and 0.47M for entity state reads and writes. These are PocketIC instruction
measurements, not replica I/O latency, retained allocation size or cycle charges.

#### Repeated parent-only delete refusals

The ordinary records Wasm at 0.30.2 handled three identical parent-only update
requests at each population. Each returned `ReferenceViolation` and preserved
the complete stable backing byte for byte. For this single-row batch the
reverse-index check validates the first surviving child and returns immediately.

| Children referencing the parent | Median whole-update cycles (3 refusals) | Same endpoint, open then refuse unknown mode (1 call) | Difference |
| ---: | ---: | ---: | ---: |
| 1 | 7,525,305 | 7,171,720 | 353,585 |
| 32 | 7,534,779 | 7,185,432 | 349,347 |
| 255 | 7,984,353 | 7,299,191 | 685,162 |

Charges are PocketIC canister balance deltas. The control uses the same request
type, database open and error reply shape. The difference includes preparing
the parent delete and checking the reference. Setup and backing snapshots were
outside the measured calls. Run `make m1-records-artifact`, then:

```sh
IC_DB_M1_RECORDS_WASM="$PWD/qualification/target/evidence/m1/records.wasm" \
  bash scripts/with-pocketic.sh cargo test --locked --manifest-path qualification/Cargo.toml \
  -p ic-db-m0-rollback-driver --test delete_costs repeated_parent_delete_refusals -- --nocapture
```

#### Experimental sorted bulk removal

A disposable copy of the locked 0.7.2 tree accepted the exact sorted removal
set through a disposable IC Storage 0.78.8 adapter. The bulk build collected
the admitted keys into a vector. After an ordinary descent reached a leaf, it
removed additional requested keys found there until the next key was outside
the leaf or another removal would violate minimum occupancy. It then saved
the leaf and resumed ordinary deletion. Internal separator replacement and
rebalancing still used the existing algorithm. No product dependency, stored
layout or published API changed.

Both installed builds used the same patched tree and experimental 256-mutation
envelope. The control called ordinary single-key removal; only the candidate
passed the entire sorted set. Instructions bracket the full commit, excluding
fixture setup and survivor assertions. These are ascending child ID requests.

| Atomic delete workload | Point commit instructions | Bulk commit instructions | Reduction |
| --- | ---: | ---: | ---: |
| 31 children and parent, adjacent index entries | 28,466,949 | 18,638,500 | 34.5% |
| 255 children and parent, adjacent index entries | 263,312,616 | 139,391,879 | 47.1% |
| 255 children and parent, interleaved indexed values | 325,414,785 | 217,825,864 | 33.1% |
| Delete odd IDs, keep all 256 even neighbors and their parent | 450,331,648 | 374,472,652 | 16.8% |

Separate instrumented builds counted removal operations for the adjacent
255-child case. Map-level node loads fell from 3,800 to 996, saves from 1,449 to
672 and sibling rotations from 15 to 10. Both performed 197 merges. Load counts
exclude recursive minimum/maximum reads internal to nodes. The uninstrumented
measurement Wasm grew 285 bytes relative to the matched control that also
contained the experimental tree code. This is not a production growth result.

Both installed paths trapped after commit, verified byte-identical stable memory
against the pre-call snapshot, then retried successfully. The sparse case
verified every surviving even row and absent odd row. The separate
[native oracle](https://github.com/dragginzgame/ic-db/blob/v0.30.3/qualification/experiments/bulk-delete/main.rs) checked every reopened key and
value against a Rust ordered map after each batch across 16 insertion-order and
batch-size combinations, including overflow values, empty root and reinsertion.
**Handoff for the next Storage engine.** The revised [tree prototype](https://github.com/dragginzgame/ic-db/blob/v0.30.3/qualification/experiments/bulk-delete/leaf-batch.patch)
takes ownership of the ordered set IC DB already prepares. Set iteration supplies
distinct keys in order with one key of lookahead, eliminating the extra vector
of physical keys. The supplier removes existing entries and returns their count;
empty input, missing keys and replay after success remove zero for those keys.
A missing key may still trigger ordinary tree rebalancing. The guarantee concerns
the logical contents. IC DB has already verified its removal set at commit time,
so it compares the count with the set size and traps on disagreement. Native
tests mix absent and existing keys, replay each set and compare the entire
reopened tree with an independent map. The existing bound on batch preparation
continues to apply. Peak heap use has not been measured. The packaged PocketIC
comparison reproduced 263,335,163 versus 139,241,210 commit instructions for
255 children plus their parent in ascending ID order. Deleting alternating
rows while retaining every neighbor used 450,434,789 versus 373,749,322.

The IC DB 0.30.3 experiment used the released Storage 0.78.9 `remove_many` contract in its ordinary
commit path. The adapter consumes the prepared set and performs one tree removal
per key. Only the experimental build applies the leaf optimization. The 32-mutation
production limit and stored formats are unchanged. The crates.io build committed
31 children plus their parent in 28,481,707 instructions and refused the 256-row
attempts intact. With the expanded test envelope, the matched 0.78.9 adapter
control and leaf prototype measured 265,929,959 and 140,499,249 commit
instructions respectively for the adjacent 255-child case. A new engine can use its own node layout. It should pass
the same count, reopen, sparse-neighbor and trap/retry cases and rerun the
point-versus-bulk cost comparison before adoption.

Run the [native oracle](https://github.com/dragginzgame/ic-db/blob/v0.30.3/qualification/experiments/bulk-delete/run-native.sh) and the
[installed comparison](https://github.com/dragginzgame/ic-db/blob/v0.30.3/qualification/experiments/bulk-delete/run-pocketic.sh) from the IC DB v0.30.3 checkout.
Pass the local source directories for the exact versions shown. Prepare PocketIC
with `make m0-setup` first. The scripts patch disposable copies and the installed
comparison uses the qualification Cargo target cache.

```sh
bash qualification/experiments/bulk-delete/run-native.sh /path/to/ic-stable-structures-0.7.2
bash qualification/experiments/bulk-delete/run-pocketic.sh /path/to/ic-stable-structures-0.7.2 /path/to/ic-storage-0.78.9
```

The current product admits both the 32- and 256-mutation delete workloads. Run the installed comparison with:

```sh
make m2-sort-costs-artifact
IC_DB_M1_RECORDS_WASM="$PWD/qualification/target/evidence/m2/sort-costs.wasm" \
  bash scripts/with-pocketic.sh cargo test --manifest-path qualification/Cargo.toml \
  --locked -p ic-db-m0-rollback-driver --test delete_costs -- --ignored --nocapture
```

The historical 32- and 256-cap experiments gave identical 32-row measurements. Cycles include endpoint overhead, database
open and two post-operation cardinality checks. Commit instructions cover
validation and storage changes. These samples exclude key discovery, application
authorization, transition rows and any other Toko indexes.

#### Historical reciprocal-reference fixture

This earlier version deleted indexed Numbered rows with known primary keys.
In the parent case, each row references the same KeyRow. The batch queues the
parent first, so restricted deletion must account for all child removals in the
final batch state. Each sample seeds a fresh canister in separate updates,
performs one measured update, and checks both maintained counts after commit or
refusal. All seeded rows are scheduled for deletion. The first table records the
original per-target seek implementation.

| Rows in batch | Reference shape | Build instructions | Commit instructions | Whole update cycles |
| ---: | --- | ---: | ---: | ---: |
| 32 | Absent target | 24,014 | 20,170,312 | 27,460,739 |
| 256 | Absent target | 334,738 | 178,153,232 | 185,862,514 |
| 31 + 1 | Children and parent | 24,010 | 21,931,688 | 29,226,904 |
| 255 + 1 | Children and parent | 335,290 | 189,647,568 | 197,360,949 |

A disposable instrumented build split the 255-child-plus-parent commit into
55.92M instructions preparing rows and index changes, 30.12M validating final
references, 102.97M removing stable-map entries, and 0.17M preparing and writing
entity state (189.33M total including counter overhead). Numbered has a secondary
index on target and ID, so each child contributes two physical removals. KeyRow
contributes its row and two indexes. This is 513 removals.

Finer counters measured 87.64M instructions before publication on the same
255-child-plus-parent fixture (86.04M with phase-only counters). The totals
below cover the instrumented intervals, including the cost of traversing the
stable map. The two range measurements include iterator and batch membership work.

| Preparation or reference work | Operations | Instructions |
| --- | ---: | ---: |
| Read existing primary rows | 256 gets | 21.23M |
| Inspect old rows and derive their index keys | 256 rows | 3.45M |
| Read old index entries and verify their owner | 257 gets | 23.10M |
| Seek a child’s incoming-reference prefix with no matching entry | 255 ranges | 24.39M |
| Traverse the parent's incoming-reference prefix and check removals | 1 range, 255 matching entries | 4.84M |
| Remaining preparation, schema traversal, accounting and probe overhead | | 10.63M |

The schema declares references in both directions. A separate installation
removed only the reference annotation from KeyRow.owner and retained its index,
values, and Numbered.target's enforced reference to KeyRow. Empty reverse seeks
fell from 255 to zero. Reference validation fell from 30.65M to 5.58M
instructions and the complete instrumented commit from 191.06M to 165.99M.
The two builds admit different relationships. This control isolates the fixture
cost and does not establish which relationships an application requires.

Splitting the same population into 32 updates of eight deletes each, keeping
the parent until the final update, cost 5.26M–7.31M commit instructions per
update. All 32 commits summed to 198.64M instructions and all updates summed to
436.61M cycles. This bounds per-call work while exposing intermediate states.

A separate stock-engine layout probe stored 255 Nat64 values in one bounded
list on a fresh Nat64-keyed entity without secondary indexes. It read back
every value before deletion, then verified absence and zero cardinality.
One delete took 473,836 commit instructions and 7,770,288 whole-update cycles,
including the post-delete checks. This models small parent-owned values.
Independently indexed variants, references to individual variants, transitions,
and the byte sizes of actual application records were outside this probe.

The current engine reuses one proven empty physical key interval while preparing
a batch. The same PocketIC driver, rows, indexes and enforced references gave
the following results without internal profiling counters.

| Delete workload | Previous commit instructions | Current commit instructions | Current whole-update cycles |
| --- | ---: | ---: | ---: |
| 32 rows, absent target | 20,170,312 | 17,776,953 | 25,067,380 |
| 31 children and parent | 21,931,688 | 19,477,172 | 26,772,388 |
| 256 rows, absent target (experimental cap) | 178,153,232 | 155,985,933 | 163,695,215 |
| 255 children and parent (experimental cap) | 189,647,568 | 165,761,779 | 173,475,160 |

The normal build reproduced both 32-row results and refused both oversized
batches intact. The expanded measurement Wasm grew by 78 uncompressed bytes.
A native regression checks surviving references at the first key past the gap,
beyond that key, and after a change in request order. Reference refusals preserve
the backing bytes. Savings depend on how many requested prefixes share an empty
interval in the physical index.

### Projected bulk primary-key reads

The measurements below used Storage 0.78.9. Run `make m2-bulk-selection` to compare three paths on the same installed Document
rows. Each returns the same ordered optional (score, ID) pairs. The probe measures
IC instructions after store open through result construction, before reply encoding.

| Input positions | Unselected note | Key distribution | Repeated projected first | Full-row bulk | Projected bulk |
| ---: | --- | --- | ---: | ---: | ---: |
| 1 | absent | distinct hits | 105,379 | 63,899 | 65,293 |
| 8 | absent | distinct hits | 981,818 | 640,384 | 649,094 |
| 32 | absent | distinct hits | 4,100,041 | 2,743,991 | 2,780,994 |
| 32 | 64 bytes | distinct hits | 4,136,755 | 2,819,572 | 2,812,051 |
| 32 | 64 bytes | repeated hits and misses | 3,975,182 | 1,623,520 | 1,625,186 |

All 12 combinations of batch size, note width and key distribution matched the
expected results. Both bulk paths read each distinct key once. Full-row reads
cost slightly fewer instructions on the narrow hit-only rows. The three-way
comparison covers this schema and these two selected fields.

On Storage 0.80.0, all 12 input combinations passed the same oracle.
For 32 distinct hits with a 64-byte note, repeated projected reads took
3,571,279 instructions, full-row bulk reads took 2,109,495 and projected bulk
reads took 2,122,429. With repeated hits and misses, the three paths took
3,467,199, 1,231,384 and 1,242,390 instructions respectively.

### Query reads and B-tree sizing on Storage 0.80.0

On IC DB 0.31.0 (`ba9accc`), the fluent scanner borrowed the value of each owned Storage range entry. Storage decoded that borrow into a new byte vector. Consuming the entry transfers the existing buffer to IC DB. The typed primary and index page readers can consume their entries too. The following matched PocketIC runs used `make m2-bulk-selection m2-listing-costs` on both variants with the same locks, toolchain and 1,024-byte node target.

| Workload | Before, instructions | After, instructions | Reduction |
| --- | ---: | ---: | ---: |
| Ordered listing, 440 results over 23 calls, including open per call | 86,109,664 | 85,606,326 | 0.58% |
| Descending ULID range, 21 IDs over three pages, after open | 699,738 | 689,792 | 1.42% |
| Same range, full rows, after open | 690,162 | 678,642 | 1.67% |
| 32 separate fluent projected firsts, distinct hits, 64-byte note, after open | 3,571,279 | 3,550,553 | 0.58% |
| Projected bulk lookup for those same 32 keys, after open | 2,122,429 | 2,122,429 | 0% |

The uncompressed query-measurement canister grew from 1,254,093 to 1,254,342 bytes. The probes checked positional bulk results and misses, ordered pages against SQLite, and both ULID projections across continuation boundaries. Charged cycles were unmeasured.

A second comparison varied only `BTreeMapOptions::node_target_bytes` at fresh database creation with the consuming reader. Storage's allocation unit stayed at 256 bytes. Stable extent is for the seeded 130-row fixture. Write totals cover the first insert, three replacements and delete, including open per operation. The 440-result listing uses the later 530-row population.

| Node target, bytes | Seeded stable bytes | Five writes, instructions | First listing page, instructions | All 23 pages, instructions |
| ---: | ---: | ---: | ---: | ---: |
| 1,024 (default) | 393,216 | 7,836,301 | 3,541,941 | 85,606,326 |
| 512 | 327,680 | 7,518,782 | 3,450,711 | 85,915,228 |
| 256 | 327,680 | 7,423,750 | 3,447,958 | 86,165,128 |

Smaller reservations saved one 64 KiB stable page and reduced write instructions on this fixture. The supplier default had the lowest complete listing cost. IC DB retains that default across store creation and migration.

### Cursorless single-result queries on Storage 0.80.0

The matched baseline includes the consuming range reader above and the default node target. In `make m2-bulk-selection`, each fluent lookup filters on one primary key and calls projected `first()`. Both runs measure after open through result construction. Removing the SHA-256 cursor binding from cursorless single-result admission saves 15,530 instructions per lookup for this shape, including a miss.

| 64-byte unselected note | Before, instructions | After, instructions |
| --- | ---: | ---: |
| One projected first, hit | 111,922 | 96,392 |
| One projected first, miss | 98,695 | 83,165 |
| 32 projected firsts, distinct hits | 3,550,553 | 3,053,593 |
| 32 projected firsts, repeated hits and misses | 3,450,543 | 2,953,583 |
| One projected bulk read, 32 distinct hits | 2,122,429 | 2,122,429 |

The same branch applies to cursorless `try_one()`; the table measures `first()`. All 12 bulk fixture combinations passed. In `make m2-listing-costs`, all 440 results matched SQLite across 23 pages. Page admission added seven instructions per call (161 total). The uncompressed query-measurement Wasm grew 40 bytes, from 1,254,342 to 1,254,382. Charged cycles were unmeasured.

A separate discarded experiment stored up to 32 key bytes inline in IC DB's in-memory map key. Projected bulk reads of 32 distinct hits fell to 2,061,325 instructions, but three full-row ULID pages rose from 678,642 to 707,668 instructions after open, and the fixture Wasm grew by 10,292 bytes. Both experiments used Storage 0.80.0's existing durable key encoding.

### Synchronous count and existence planning on Storage 0.80.0

Run `make m2-filter-costs` to compare synchronous count and existence calls on an installed records canister. Both builds included the cursorless single-result change above. Only the second build skips the cursor binding hash for synchronous count plans. The figures cover handler instructions from before database open through the result. Each before/after pair returned the same value and had the same examined-entry and row-fetch counts. The fixture checked stable-memory bytes before and after each set of reads.

| Filter and terminal | Before | After | Reduction |
| --- | ---: | ---: | ---: |
| Membership count, early hit | 477,676 | 454,416 | 4.9% |
| Membership existence, early hit | 429,100 | 405,840 | 5.4% |
| Empty-title count | 311,984 | 297,065 | 4.8% |
| Validated count over six rows | 343,479 | 328,583 | 4.3% |
| Membership count, late hit | 481,012 | 457,752 | 4.8% |
| Membership existence, late hit | 584,516 | 561,256 | 4.0% |

The uncompressed query-measurement Wasm grew from 1,254,382 to 1,254,468 bytes (+86). In the paginated control, the complete 440-result listing matched SQLite over 23 calls and cost 85,607,085 instructions, up 598 across all pages. Charged cycles were unmeasured.

### Key-only range counts on Storage 0.80.1

Both installed builds use published Storage 0.80.1, the default B-tree sizing, and synchronous count admission above. The baseline advances ordinary entries and the candidate uses `keys_range` in IC DB's key-count loop. Row-validated counts keep reading rows. Run `make m2-count-profile` and `make m2-filter-costs`. The threshold and budget arms come from [Storage's consumer qualification](https://github.com/dragginzgame/ic-storage/blob/497fe5c/qualification/README.md#ic-db-count-and-threshold-comparison).

| Workload | Entry range, instructions | Key range, instructions |
| --- | ---: | ---: |
| 511 matching primary keys, after upgrade | 3,548,602 | 3,192,010 |
| Same range, threshold of eight with eight work units | 155,358 | 149,714 |
| Same range, validated count | 6,150,141 | 6,150,141 |
| One row with an 8-byte blob, including open | 272,742 | 271,243 |
| One row with a 1,024-byte blob, including open | 298,865 | 271,745 |

The first three measurements exclude the 553,279 instructions for opening the 512-row fixture in both builds. All 180 primary-range observations agreed on counts, threshold outcomes and work-limit refusals. At 512 matches the ordinary and validated counts succeeded with 512 units. The 31-unit count refused and the eight-hit threshold refused at seven units. The driver checked backing preservation. Count-profile Wasm grew from 400,830 to 400,837 uncompressed bytes. Charged cycles were unmeasured.

### Experimental bulk reads on Storage 0.80.1

A disposable build compared ordinary `get_many` with Storage's test-support-only `visit_sorted_keys` on the same installed Document fixture. Both builds enabled the same Storage feature. The prototype grouped encoded keys by input-position mask, visited the sorted distinct keys, and decoded each hit into its original slots. Both builds used point lookup for one input. All 12 cases passed the positional oracle. The measured interval includes grouping and result construction after database open.

| Projected bulk read, 64-byte note | Point lookup instructions | Shared traversal instructions |
| --- | ---: | ---: |
| 8 distinct consecutive hits | 510,079 | 241,304 |
| 32 distinct consecutive hits | 2,122,557 | 773,541 |
| 32 positions with repeated hits and misses | 1,242,458 | 584,014 |

The query-measurement module grew from 1,255,482 to 1,264,514 uncompressed bytes, including IC DB grouping code. This experiment measured clustered and mixed probes. At 0.80.1 IC DB's product bulk path used point reads. [Upstream results and request for a supported fallible visitor](https://github.com/dragginzgame/ic-storage/issues/12#issuecomment-7163588376)

### Exact-key fluent reads on Storage 0.80.1

When the final lower and upper physical bounds are both inclusive and equal, the shared scanner uses one map lookup. Other ranges retain their directional iterator. The two installed release builds below used the same source directory, toolchain, Storage 0.80.1 and query-measurement features. Reproduce the workloads with `make m2-bulk-selection m2-filter-costs m2-listing-costs`.

| Workload | Range iterator, instructions | Exact-key lookup, instructions |
| --- | ---: | ---: |
| Projected first, one hit | 96,413 | 90,287 |
| Projected first, one miss | 83,186 | 76,971 |
| 32 projected firsts, distinct hits | 3,054,265 | 2,776,834 |
| One projected bulk read, same 32 hits | 2,122,557 | 2,122,557 |
| Indexed membership existence, late hit | 561,321 | 520,410 |
| Ordered listing, 440 results over 23 pages | 85,568,284 | 85,587,546 |

The projected reads use the Document fixture with a 64-byte unselected note and measure after store open. Existence and listing include open. The late hit examined five probes and fetched one owner in both builds. Both listings matched SQLite on every page. The uncompressed canister grew by 391 bytes, from 1,255,429 to 1,255,820. Charged cycles were unmeasured.

### Bulk primary-key reads on Storage 0.80.2

IC DB uses the published fallible sorted-key visitor with default Storage features. The point-read control and production candidate used identical lockfiles, compiler, feature selection and `make m2-bulk-selection` fixture. Instructions cover work after database open through construction of the ordered result. They include encoding, grouping, traversal and row decoding. Each result was checked against the expected input positions and misses on all three paths: repeated projected first, whole-row bulk and projected bulk.

| Projected read, 64-byte unselected note | Point reads | Production | Reduction |
| --- | ---: | ---: | ---: |
| 8 consecutive hits | 509,373 | 235,071 | 53.9% |
| 32 consecutive hits | 2,122,557 | 719,622 | 66.1% |
| 32 positions with repeats and misses | 1,242,458 | 562,933 | 54.7% |
| 32 scattered hits in reverse input order | 3,139,663 | 1,577,386 | 49.8% |
| 32 scattered misses in reverse input order | 2,931,693 | 1,324,949 | 54.8% |
| 32 copies of one hit | 233,308 | 231,819 | 0.6% |

The scattered workload added 256 even keys to the original 32-row population. The uncompressed measurement canister grew from 1,255,557 to 1,260,234 bytes (+4,677). All 15 input combinations passed. IC DB peak heap and charged cycles were unmeasured. [Storage visitor contract](https://github.com/dragginzgame/ic-storage/blob/e7c46dc/crates/ic-storage/src/adapter/map.rs#L176)

### Exact-key counts on Storage 0.80.2

When every remaining predicate is proven by the physical key and the final bounds are the same inclusive key, IC DB counts it with a single Storage presence check. `make m2-filter-costs` compares this with opening a key-only iterator at the same bounds. Both installed builds used the same Storage version, fixtures and feature selection. Each exact probe has a one-candidate work limit. Handler instructions include database open.

| Query | Key-only iterator | Point presence check |
| --- | ---: | ---: |
| Exact ID, hit, 8-byte blob | 260,599 | 240,264 |
| Exact ID, miss, 8-byte blob fixture | 261,814 | 257,395 |
| Exact ID, hit, 1,024-byte blob | 261,069 | 240,734 |
| Exact ID, miss, 1,024-byte blob fixture | 261,744 | 257,325 |
| At least two matches for one existing ID, 1,024-byte blob | 260,295 | 240,584 |
| Open-ended range containing the same row | 271,858 | 271,883 |

All 16 filter cases returned the same values and examined/fetched counts. Each hit examined one key, each miss examined zero, and neither fetched a row. The eight-byte and 1,024-byte fixtures preserved their stable bytes. The uncompressed measurement Wasm grew from 1,260,663 to 1,260,918 bytes (+255). Charged cycles were unmeasured.

### Installed descending ULID time listing

`make m2-listing-costs` runs a read-only PocketIC query selecting primary keys in
descending order. Of 23 rows, 16 IDs carry millisecond 100 and five carry
millisecond 101. One ID on each side falls outside the requested interval
`[100, 102)`. Both page boundaries fall inside millisecond 100. Each continuation
travels through the caller as bytes before the next query.

The driver runs the listing twice, projecting the ID once and fetching the full
three-field entity once. Each run follows its own cursor and checks every ID.
Both examine one primary-map entry per result and validate the row stored in
that entry.

| Page | Rows returned | Open instructions | ID projection instructions | Full row instructions | Engine output bytes (ID / full row) |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 8 | 170,919 | 249,074 | 244,582 | 128 / 200 |
| 2 | 8 | 170,997 | 270,536 | 267,297 | 128 / 200 |
| 3 | 5 | 170,997 | 195,990 | 192,332 | 80 / 125 |

Open includes host setup. Query instructions cover cursor decoding through
fetch. Across the three pages, ID projection used 1.6% more query instructions
and produced 36% fewer logical output bytes. Both probes return the same IDs
over Wire after the counters stop. These calls measure neither transport savings
nor charged cycles.

### Installed grouped Duration costs

Run `make m2-duration-costs` to install the query-measurements Wasm in PocketIC.
Each call opens the records store and groups TimeRow by zone, computing count,
sum and average of the optional delay in one scan. All rows belong to one zone.
Delay is the row ID in milliseconds except on every fourth row, where it is absent.

| Rows examined and fetched | Store open instructions (including host setup) | Summary instructions | Whole update cycles | Same endpoint skipping database work (cycles) |
| ---: | ---: | ---: | ---: | ---: |
| 2 | 167,639 | 126,253 | 7,324,660 | 7,028,702 |
| 16 | 174,328 | 305,485 | 7,510,560 | 7,028,735 |
| 96 | 193,773 | 1,457,445 | 8,682,446 | 7,028,702 |

The update wrapper makes cycle charges observable. The instruction counters exclude
request decoding and reply encoding. At 96 rows the result was 72 present delays,
3,456 ms total and 48 ms average.

The retained-job fixture groups 16 interleaved rows by timestamp and summarizes
the required Duration field. Each group has eight rows. Their sums are 12 and
20 ms, and both averages round to 2 ms. The same-Wasm upgrade occurs after
the first checkpoint in the six-candidate run. Each resume reopens the database
and job allocation. Run `make m2-jobs` for the installed regression.

| Candidates per advance | Rows processed this call | Handler instructions | Whole update cycles |
| ---: | ---: | ---: | ---: |
| 32 | 16 | 1,047,766 | 8,138,446 |
| 6 | 6 | 867,290 | 7,955,976 |
| 6 | 6 (first resume after upgrade) | 1,990,144 | 9,079,175 |
| 6 | 4 | 874,960 | 7,965,849 |

The cycle totals cover advances only. Seeding, job creation and the upgrade are
outside the measurements. The two schedules returned identical completed groups.

The installed overflow case checkpoints a valid group and a second group holding
`Duration::MAX`. Adding one millisecond to the second group refuses the entire
summary with `ArithmeticOverflow`. Retrying the same sequence returns the same
error, and both attempts preserve the full stable-memory snapshot. After
cancellation and correction of the source row, a fresh job returns both groups
and the cancelled handle is rejected. The corrected sum of `u64::MAX`
milliseconds over two rows averages to exactly 2^63 milliseconds after rounding.

### SQLite reference checks

Run `make m2-sqlite-reference` for native differential checks. The same suite
runs through `make m2-queries`. The qualification-only crate seeds an in-memory
SQLite database and IC DB with the same rows. SQLite is bundled with the test
crate and introduces no product or CLI dependency.

- Compare grouped Duration counts, sums and rounded averages against SQLite integer
  arithmetic. Check filtering by the completed average and ordering across tied,
  zero and all-absent groups, including a half-millisecond tie above 2^53.
- Page distinct ranks where lane equals rank and the row is visible. The native
  test reopens the database and round-trips the cursor between calls. In both
  directions a one-candidate budget examines all 25 rows exactly once. A
  one-byte output budget returns the same four ranks in order and examines
  28 candidates, including three retries for ranks that could not fit.
- Rank lanes by their count of distinct visible rank/price pairs across 128 rows.
  Include absent prices, require six distinct offers, and break count ties by lane.
  Compare the top three with SQLite in one call and in seven-candidate steps.
  Each retained result page contains one completed group.
- The installed-Wasm companion in `make m2-job-envelope` ranks categories by
  distinct numeric amounts on a separate 128-row fixture. It upgrades to the
  same executable after row 63 and checks the top three against SQLite at row
  128. In PocketIC, the first advance after upgrade used 2,233,805 instructions
  and 9,321,934 cycles. The other 18 advances used 992,614–1,071,545
  instructions and 8,080,103–8,159,333 cycles each. These are advance calls
  only. Installation, upgrade, seeding and job creation are outside the figures.
- Move a priced row between groups so a different group enters the top two by sum while two summary jobs share the source.
  Compare the completed job’s pages with SQLite before the move and a fresh
  query with SQLite after it. The partially scanned job must invalidate.
- Check existence and counts for a list of IDs containing a duplicate, a missing ID,
  and a visible row replaced by another ID in one batch. Compare with SQLite
  after commit, after a refused write, and after reopen. A one-candidate scan
  may prove existence on its first match. An unresolved scan must return a work-limit error.
- Compare automatic whole-entity, category and sparse-index counts before and
  after a mixed write batch, a refused batch and reopen. Check individual keys
  when one row releases a prefix and another enters it at the same price.
- Compare both directions of a compound-index listing against SQLite's ordered
  IDs. Replay every observed cursor against the expected suffix, including ties,
  sparse empty pages and a matching row deferred by the output-byte limit.
- Compare synchronous and retained first-occurrence DISTINCT with the first qualifying
  position for each price in SQLite. Exercise forward and reverse compound-index
  traversal, tied ranks, absent prices and one-candidate steps with single-key pages.
- Compare grouped sums and non-null counts with SQLite using exact integer
  cents. Hand-calculated IC DB averages at scale two are 1.24, 1.26 and absent.
  Check synchronous results and reopen both stores between retained steps with
  work limits of one, three and five candidates.
- Compare ranked summaries by count, sum and rounded average in both directions.
  SQLite computes ties-to-even with integer cents, orders by measure and lane,
  and limits to four groups. Repeat with count, sum and rounded-average filters together. Check every result field in one synchronous call
  and across single-group retained pages.

The frozen predecessor also checked cursor suffixes and used a native SQLite
reference for shared semantics. [IcyDB continuation regression](https://github.com/dragginzgame/icydb-legacy/blob/6d421e3/crates/icydb-core/src/db/session/tests/cardinality_tiebreak/seek_intersection.rs#L195) ·
[IcyDB reference tests](https://github.com/dragginzgame/icydb-legacy/blob/6d421e3/crates/icydb-core/src/db/session/tests/tier_c_reference.rs#L257).

### Document replacement costs

Matched PocketIC runs edited the seeded Document through the ordinary
`replace_document` update on the three-index fixture. Each run checked the
stored fields and one revision advance after every edit. The balance delta
covers the update call, with verification reads outside the interval.

| Changed fields | Index entries changed | Cycles before | Cycles after |
| --- | ---: | ---: | ---: |
| Note | 0 | 8,648,870 | 7,894,293 |
| Title | 1 | 8,656,281 | 8,174,417 |
| Title, score and priority | 3 | 8,651,964 | 8,649,828 |

Before Wasm SHA-256 `4c02ba76ef91fd6cfe13651653d449f5a6970640636bf44d8672916af476c234`;
after `72079ba445366c2e698d328001b4a8a72389385ce83eb32c8711e4554cf3f7c4`.
The 32-row write-envelope probe on both artifacts verified raw index and row
bytes, refusal, trap rollback, upgrade and deletion. Inserts and identical
replacements used the same instructions in both runs.

```sh
make m2-sort-costs-artifact
IC_DB_M1_RECORDS_WASM="$PWD/qualification/target/evidence/m2/sort-costs.wasm" \
  bash scripts/with-pocketic.sh cargo test --locked --manifest-path qualification/Cargo.toml \
  -p ic-db-m0-rollback-driver --test console_aggregates document_replacement_costs -- --ignored --nocapture
```

### Three-engine performance matrix (0.23.4)

[Full 1,188-row CSV](measurements/0.23.4-three-engine.csv), measured November 18, 2026.
The benchmark compares the IC DB worktree, frozen IcyDB 0.310.2 at `6d421e3`
and bundled SQLite 3.54.1. All use the same three integer fields, ID primary key
and secondary index on (category, ID). Balanced and skewed data each run at 32,
128 and 511 rows, with the distribution and filter parameters specified in the
[broad query matrix](#broad-query-matrix-019).

**Balanced 511-row fixture.** Native columns are median microseconds. IC columns are settled instructions in millions. Inserts were sampled while growing from 128 to 511 rows.

| Operation | IC DB µs | IcyDB µs | SQLite µs | IC DB M instr. | IcyDB M instr. |
| --- | ---: | ---: | ---: | ---: | ---: |
| Insert one row | 22.52 | 170.25 | 10.12 | — | — |
| Replace amount only | 22.05 | 154.04 | 13.65 | — | — |
| Replace category and amount | 30.00 | 208.63 | 13.50 | — | — |
| Primary hit (ID 255) | 3.19 | 23.23 | 2.25 | 0.64 | 1.28 |
| Primary miss | 3.67 | 22.04 | 1.98 | 0.74 | 1.25 |
| First ten in category 3 | 31.46 | 121.23 | 10.61 | 1.89 | 5.00 |
| Missing category listing | 3.06 | 46.69 | 5.65 | 0.80 | 2.16 |
| Whole-entity count | 2.66 | 28.31 | 1.41 | 0.63 | 1.42 |
| Category 0 count (IC DB validates owners) | 369.62 | 32.88 | 5.64 | 15.29 | 1.50 |
| Missing category count | 3.65 | 32.19 | 2.88 | 0.83 | 1.51 |
| Ascending category 3, minimum 950, first eight | 376.06 | 402.62 | 28.39 | 15.43 | 15.11 |
| Descending category 3, same filter | 389.79 | 404.26 | 29.21 | 16.00 | 15.35 |
| Compound order, minimum 500, first eight | 50.81 | 168.33 | 17.76 | 2.38 | 5.85 |
| Sort category 0 by amount, minimum 500, first eight | 162.53 | Refused | 32.12 | 7.67 | Refused |
| Group count | 191.52 | 1,104.04 | 81.69 | 8.72 | 40.68 |
| Group sum | 195.75 | 1,252.09 | 88.51 | 8.83 | 44.30 |
| Group minimum | 208.94 | 1,190.20 | 93.47 | 9.34 | 41.94 |
| Group maximum | 206.34 | 1,189.85 | 90.94 | 9.33 | 41.94 |

The balanced category-3 listing above has 128 candidates in its category/ID
index range. The fixture formula puts the eighth qualifying row at candidate
121 ascending (ID 483) and 124 descending (ID 19). These positions are derived
from the source tuples. The selected index supplies the requested order, while
the amount threshold still requires checking candidate rows. The 0.23.7
primary-equality change applies to requests specifying one exact ID. Neither
listing specifies an ID.

For prefix cardinality with no row predicate, the [matched count paths](#prefix-count-paths-0234)
also measure IC DB’s `count_index_entries()` on these populations.

**Reading the CSV.** Each population/distribution has 195 read cases and three
writes. Native columns are median nanoseconds per call. The last four columns
are PocketIC instructions before and after upgrade. Blank cells have no sample.
Legacy refusal 174 means its fluent page API refused a sort requiring
materialization. The result from each successful native query was compared with
SQLite; the independent PocketIC suite checked results against source tuples.

- `lookup-ID`, `prefix-C` and `count-C` are primary lookup, first ten indexed
  rows and exact count respectively. `all` counts the full entity. The IC DB
  populated-category count verifies owner rows; legacy maintains prefix counts.
- `listing-M-cC-minV-limitN` filters by minimum amount. Modes 0 and 1 list the
  category by ID ascending and descending. Mode 2 lists all categories in
  category/ID order. Mode 3 sorts the category by descending amount, then ID.
- `group-M-cC-minV` groups by category after filtering. Modes 0 through 3 are
  count, sum, minimum and maximum. The `all` category includes every row.
- Writes measure single-row insert, amount-only replacement and replacement of
  both category and amount. Each replacement was read back before restoring
  the original row outside the timing interval.

**Native method.** Release profile, Rust 1.100.0, Linux x86-64, AMD Threadripper
7970X. The engines used in-process memory backing and an existing database or
connection. Legacy entered its request/session boundary on each call and
explicitly settled startup/recovery after writes. SQLite executed an autocommit
write or prepared, ran and collected a query per call. SQL text construction
was outside the interval. IC DB and legacy used their typed APIs. Reads had one
correctness warm-up and nine timed samples per case, rotating engine order.
Replacements used nine timed samples. Insert medians cover the rows added
between successive population sizes. Native timings include result collection
and exclude transport, result comparison and simulated IC execution. The write
times cover memory-backed operations; disk sync and power-loss durability were
outside the workload.

**PocketIC method.** Both IC engines ran 4,680 reads in total. Among 1,908
successful pairs, IC DB used fewer instructions in 1,668 and legacy in 240.
There were 432 legacy sort refusals. At 511 skewed rows, counting category
zero (415 matching owners) took 48,723,250 IC DB instructions and 1,555,756
legacy instructions before upgrade. SQLite ran natively only. The IC DB query
host measured 357,338 uncompressed Wasm bytes versus 3,297,394 for legacy.
Initial startup took one call and 7,382,507 cycles for IC DB versus three
calls and 32,850,054 cycles for legacy on this host. These figures cover the
selected query endpoints and startup policy. Retained aggregates, migration,
filesystem-backed SQLite and canister-scale concurrency were outside this run.
The [matched write measurements](https://github.com/dragginzgame/ic-db/blob/v0.42.5/qualification/README.md#recorded-matched-measurements) retain their
own workload and revision.

Commands used at the recorded revision:

```sh
export IC_DB_QUERY_MATRIX_DIR="$PWD/qualification/target/evidence/query-matrix-0234"
make m2-query-matrix
IC_DB_NATIVE_MATRIX_CSV="$IC_DB_QUERY_MATRIX_DIR/native.csv" \
  cargo test --release --locked --manifest-path qualification/Cargo.toml \
  -p ic-db-icydb-baseline-canister --test native_matrix -- --ignored --nocapture
```

The native CSV and the PocketIC `queries.csv` share the profile, population
and case keys. The Wasm SHA-256 values for this run are
`834ab2926dfb5172239b6c5b45a274f3f2fdb2329bc9858f8ba611718019a5fc` (IC DB)
and `72e52c1c4834e8e522168f00b047965150ade37cd2970aae3862f225739d4fac` (legacy).

### Prefix count paths (0.23.4)

`make m2-count-paths` runs the settled and post-upgrade count probes against
the same 32-, 128- and 511-row distributions as the three-engine matrix.
The original IC DB profile measured both terminals in one Wasm, including database open.
Legacy uses `execute_exact_count()` on its maintained prefix metadata. The
driver checks exact answers against the fixture tuples and stable memory
before and after each set of queries. [All 36 comparisons](measurements/0.23.4-prefix-counts.csv)

| 511-row fixture | Matches | IC DB validated count, instructions | IC DB index-entry count, instructions | Legacy maintained count, instructions |
| --- | ---: | ---: | ---: | ---: |
| Balanced, category 0 | 127 | 15,313,662 | 1,742,488 | 1,501,147 |
| Skewed, category 0 | 415 | 48,821,714 | 3,801,711 | 1,555,246 |
| Skewed, category 3 | 32 | 4,677,749 | 1,032,490 | 1,562,617 |
| Skewed, missing category | 0 | 829,540 | 823,634 | 1,560,949 |

For 415 matches the index-entry path saves 92.2% of the validated count's
instructions, with 2.44 times the instructions of legacy’s maintained count.
The former visits one index entry per match; the latter pays counter maintenance
on writes. Both IC DB paths use a 512-candidate cap here. The native
`index_entry_counts_are_bounded_and_independent_of_owner_rows` regression at 0.23.4 also
checked exact-boundary refusal and a dangling entry. The different benchmark
Wasm and timing boundary account for slightly different absolute readings
from the broad matrix. IC DB Wasm SHA-256
`7a2e25d1f090aa59b8e5261c0b33d4b13c0fa86a79cbb2e27985d68e1de6dadc`;
legacy `88fc1aa3a228ecde1458842a461c6a19612c5b9cf630e7899b8debfe599c491c`.


### Indexed existence with a residual equality (0.29.1 worktree)

The 511-row fixture has an index on `(category, id)`. A category equality narrows the candidate range. Checking a second equality on the unindexed amount requires the owner row. The driver uses independent source tuples to find the first match in ID order and checks the exact examined and fetched counts for every successful call. The matched category-only comparison also runs against frozen IcyDB. The additional amount-filter measurements below cover IC DB only.

In the skewed fixture, category zero contains 415 rows. After upgrade the first matching amount appeared on candidate 1 or 64, depending on the request. Amount 1001 was absent.

| Amount | Candidate budget | Outcome | Handler instructions |
| ---: | ---: | --- | ---: |
| 370 | 1 | Present | 990,546 |
| 850 | 63 | Work limit reached | 7,973,894 |
| 850 | 64 | Present | 8,061,082 |
| 1001 | 414 | Work limit reached | 49,354,295 |
| 1001 | 415 | Absent | 49,496,247 |

The same boundaries held before upgrade and on the balanced 127-row category. A positive answer can finish on the final unit of work. An absent amount requires exhausting the selected category; a shorter budget yields `Error::Limit`. Each read set preserved stable backing. Reproduce with `IC_DB_QUERY_MATRIX_DIR="$PWD/qualification/target/evidence/exists-residual-0291" bash scripts/measure-records.sh exists`.

#### Adding amount to the indexed prefix

A disposable build added `(category, amount, id)` alongside `(category, id)`. The same fluent call supplied both equalities and no index hint. Both hit cases examined and fetched one owner. The missing pair examined and fetched zero. All three completed with a budget of one, before and after upgrade on both distributions.

Handler instructions for the skewed 511-row fixture after upgrade, using the same budget in each paired measurement:

| Amount and result | Candidate budget | Original index | With compound index |
| --- | ---: | ---: | ---: |
| 370, early hit | 1 | 990,546 | 1,007,134 |
| 850, late hit | 64 | 8,061,082 | 983,807 |
| 1001, absent | 415 | 49,496,247 | 812,323 |

Seeding the same 511 skewed rows took 711,873,832 handler instructions with the original index and 864,213,521 with both indexes, a 21.4% increase across the inserts. The compound index paid off most for late hits and misses. The original index already answered an early hit with one owner read. These are fixture measurements for one schema and data distribution.

Reproduce the additional arm by applying the [schema and expected-work patch](https://github.com/dragginzgame/ic-db/blob/ca15371e88f2f2060f2cacbc69901bc525f11e45/qualification/experiments/exists-compound-index.patch) in a disposable checkout of `ca15371`, then running the same existence comparison with a separate `IC_DB_QUERY_MATRIX_DIR`. The frozen engine retains its original category-only workload.

### Indexed existence (0.23.7)

Run `bash scripts/measure-records.sh exists` to compare a category equality
lookup against frozen IcyDB `6d421e3`. IC DB calls fluent `.exists()` with a
one-candidate work limit and validates the owner on a hit. The legacy typed
query uses `.execute_exact_count() > 0`, which reads maintained prefix
metadata. Both handlers include database opening and return a boolean.
The instruction counter excludes transport framing and fixture updates.

The matrix checks categories 0, 3 and 99 against the original input tuples at
32, 128 and 511 rows on balanced and skewed data, before and after upgrade
settling. All 36 pairs agreed and stable backing was identical across each
group of reads. IC DB used 37–60% fewer handler instructions across these
pairs. The settled 511-row skewed fixture measured:

| Category | Matching rows | IC DB instructions | Frozen IcyDB instructions |
| --- | ---: | ---: | ---: |
| 0 | 415 | 966,946 | 1,554,918 |
| 3 | 32 | 945,783 | 1,562,289 |
| 99 | 0 | 831,164 | 1,560,621 |

[All 72 observations](measurements/0.23.7-indexed-existence.csv). Wasm SHA-256
was `2972e6b4b878d82de272da56a94314f624d2550d16789421333ac8ff02954e02` for
IC DB and `18f65881f60bb0d77642bdf656f4112a233e026c8376aa05af72b5c264d0d528`
for IcyDB. Exact counting still has different scaling because it must establish
the total number of matches.

### Automatic prefix counts (0.23.5)

The count-path workload also measures `.filter("category", Eq, category).count()`
without an index hint. All 36 combinations of population, distribution, category
and upgrade phase returned the tuple-oracle answer and preserved stable memory.
Each IC DB measurement includes opening the database. The automatic path used
4,242–4,302 more instructions than explicitly counting index entries on the
same Wasm. [Matched results](measurements/0.23.5-automatic-counts.csv)

On the settled 511-row skewed fixture, counting 415 matches used 3,805,989
instructions automatically, 3,801,747 with the explicit index prefix, 48,841,362
with owner validation and 1,555,246 with legacy maintained counts. With 32
matches the automatic path used 1,036,816 and legacy used 1,562,617.
The frozen engine revision remains the one recorded above. This run used
Storage 0.78.2 and qualification transport Wire 0.25.0.

Reproduce with `make m2-count-paths`. IC DB Wasm SHA-256
`b917785f39292a806bf28d34e75a0ee5f871f2bd0be38d534273ce33f3b5a984`,
legacy `d50e4e97e0676f81e1892f64681cdd34e81761f1f9d0d9b1e531ac52ede6904b`.

### Primary-key range count costs (0.23.5)

`make m2-count-profile` measures `1 <= id < upper` on the same installed IC DB
Wasm using `.count()` and `.count_validated()`. The driver checks both results
against the inserted tuples and checks stable memory after every call. The 36
matched observations include 32, 128, 256 and 512 stored rows, with before/after
upgrade pairs at 32 and 512 rows. [Matched observations](measurements/0.23.5-primary-range-counts.csv)

| Matching rows after upgrade (512 stored) | Automatic count, instructions including open | Validated count, instructions including open |
| ---: | ---: | ---: |
| 1 | 662,235 | 670,574 |
| 32 | 823,831 | 1,045,533 |
| 256 | 2,237,370 | 3,977,700 |
| 511 | 3,886,755 | 7,352,708 |

Opening the database cost 531,712 instructions for both paths in these calls.
At 511 matches, skipping row validation saved 47.1% including opening. At
512 matches both paths returned `Limit` at the 512-candidate work bound.
The measurements cover Nat64 primary keys and scalar rows on Storage 0.78.2.
The counters cover database opening and query execution inside the endpoint.
Wasm SHA-256 `b67f0d8d87ac327cdd1dd849ff63ca84f02690f6796e5faa45af650d130e62af`.

### Filtered ordered listing with automatic index selection (0.23.5)

Run `make m2-listing-costs`. The native SQLite fixture replays every observed
cursor in both directions with and without an index hint. The installed PocketIC
fixture selects published documents for entry 1, ordered by score descending
and then ID descending, with a 20-ID page limit. Scores repeat. The fixture
includes a published, higher-scoring document belonging to entry 2.

Both fluent calls specify the same filters and order. One additionally selects
`using_index("entry_id,score", &[1_u64.into()])`. Each consumes its own cursors.
SQLite independently supplies the complete ordered ID sequence. Every page
matched its corresponding slice, and both calls reported identical candidate
and fetch counts on all 49 page pairs. All three traversals returned 40 IDs.

| Work / byte budget per page | Pages | Empty pages | Candidates examined / rows fetched | Automatic instructions, total | Hinted instructions, total |
| --- | ---: | ---: | ---: | ---: | ---: |
| 128 / 160 | 3 | 1 | 129 / 129 | 17,860,706 | 17,823,498 |
| 5 / 160 | 26 | 10 | 129 / 129 | 28,956,460 | 28,695,886 |
| 32 / 16 | 20 | 0 | 147 / 147 | 27,683,890 | 27,537,576 |

The five-candidate cap produced empty pages with advancing cursors. At 16 bytes
only two IDs fit. Replaying the same cursor with more space exposed the next
matching ID, and the narrow traversal subsequently returned it. Repeated visits
are included in the totals. The extra wide-page checks are outside the totals.

Instructions include opening the database, constructing and executing the query,
and collecting IDs and the continuation inside the measurement endpoint. The
counters exclude transport framing. The canister's stable bytes matched before
and after the workload. The automatic path used 0.21–0.91% more instructions
over a full traversal on this fixture. [Per-page measurements](measurements/0.23.5-ordered-listing.csv)

The cursor-suffix check follows frozen IcyDB's ordered-seek regression at
`6d421e3`. IC DB uses its existing compound-index traversal and a residual
visibility filter. The measurement Wasm SHA-256 was
`d12ea9a673031c6e7c4caf62fecc42316a097765479f1dd8e0818bd03ca8ea57`.
[IcyDB cursor regression](https://github.com/dragginzgame/icydb-legacy/blob/6d421e3601a3d71e42af23ea5fe6b168cb6ef2ac/crates/icydb-core/src/db/session/tests/cardinality_tiebreak/seek_intersection.rs#L195)

### Filtered top 20 with and without an ordering index

`make m2-listing-costs` also selects published documents for entry 1 with
`id <= 100`, ordered by score and ID, both descending. Every eligible document
carries the same score in the indexed `score` and unindexed `previous_score`
fields. Using two fields keeps the population, executable and projection fixed.
The second field is optional and present on every eligible row. SQLite supplies
the expected top 20 independently. The indexed page has a live continuation.
Complete sorting returns a terminal top 20 after examining the primary range.

| First 20 IDs, work 256, output 160 bytes | Candidates | Owner rows fetched | IC instructions | Repeat in reverse call order |
| --- | ---: | ---: | ---: | ---: |
| Compound index | 87 | 87 | 12,320,176 | 12,320,136 |
| Complete sort | 100 | 100 | 2,197,651 | 2,197,611 |

With work 1, the index returned an empty page with a continuation after its first
nonmatch. Complete sorting returned `Limit`. Both successful paths matched
SQLite and all reads preserved stable memory. Counters cover opening the database
through result construction on a warm PocketIC canister. These measurements
cover the first 20 IDs only. They do not isolate the cost of owner lookup or
establish a general planner threshold. Measurement Wasm SHA-256:
`1ca1c863788a5d5d647056770dd116a2cb54b47fe9bf481ff0eae15473cda882`.

### Ordered listing beyond one call's scan budget

The Toko marketplace's most-recent listing orders by creation time after a
bounded live-listing scan. It defaults to 50 rows, accepts 1–100, supports
offsets and returns the filtered population size. The 50,000-row scan ceiling
is a source limit. Actual traffic and population were not measured.
[Pinned application query](https://github.com/dragginzgame/toko/blob/d7bd2eadcd2e0edd71c2179fe9cd577f36f2c2b5/fleets/toko/market/src/ops/query.rs#L324)

`make m2-listing-costs` models the ordered-page portion with 530 documents,
a fixed parent, residual visibility, a scalar rank and 20 IDs per page.
IDs break rank ties in descending order. The highest rank occurs on both
sides of the 512-candidate work boundary. The automatic compound-index path
examined 20 candidates for the first 20 IDs (4,295,625 instructions).
Across 23 calls it returned all 440 qualifying IDs in SQLite order
(103,666,541 instructions). Sorting on an unindexed copy of the same rank
returned `Limit` even with the maximum work budget. Measurement Wasm SHA-256
`032ab1ddf17f4b19b24ca4be088e973b0d9c800f08e89b148b40778e10d11957`.

This supports using an ordering index for this query shape. Full rows, expiry,
the application's tie behavior and arbitrary offsets remain application questions.

On the 0.27.4 working tree, reusing validated index-owner bytes for the row
lookup reduced the same 23-call listing from 106,018,381 to 106,015,207 IC
instructions. Both runs returned the same 440 IDs in SQLite order. The first
page examined 20 candidates in both runs, and all 15 measured writes had
identical instruction counts. The change consolidates four owner lookup paths
with negligible instruction savings on this workload.

The native SQLite suite pairs a two-ID page with the full filtered count under
one `DatabaseSession::read()` guard. A second session handle's write receives
`BorrowConflict` while the guard is held. After release, one batch moves ID 1
later in rank order and makes ID 2 visible before the cursor. The first page
contained IDs 1 and 3 with total 4. The continuation returns IDs 8 and 1 with
total 5, while a fresh page returns IDs 2 and 3 with total 5. Each agrees with
SQLite computing the count before applying the seek position. Four examined
candidates suffice for each tested page; an exact count under that same budget
returns `Limit`. The full count on this small fixture uses its own work budget.

For a different sort field on the same 530-document fixture, the compound-index
experiment also checks bounded sorting. The order uses the unindexed copy of the
score. The engine scans the 440 published documents in the selected entry,
fetches all 440 owners and returns SQLite's top 20 in 81.23M IC instructions.
When ordering by the indexed score, the first 20 IDs cost 4.25M instructions
and the result has a live continuation. The complete sort has a terminal result.

### Exact listing totals with a matching compound index

Run `make m2-listing-costs` with the ordinary schema, then with the additional
and replacement index experiments below. Each fresh installation executes the
same ordinary `.count()` for entry 1's published documents. The timer includes
database opening and the terminal call, including a refusal. SQLite supplies
the expected total. Each call in this table allows 512 examined candidates.

| Documents / matches | Original (entry, score) | Both indexes | Replacement (entry, published, score) |
| --- | ---: | ---: | ---: |
| 130 / 40 | 17.39M instructions | 0.86M | 0.77M |
| 530 / 440 | `Limit` after 82.57M instructions | 4.25M | 4.17M |

At 130 documents the original examined 129 candidates and fetched 129 rows.
With both equality fields leading the wider index, ordinary count visited one
key per match and fetched zero rows. Both wider schemas also succeeded with
work budgets of 41 and 441 respectively. The spare visit allows the traversal
to establish exhaustion. Cost still grows with the matching population.

At 130 documents the median publication toggle over three rounds cost 1.70M
instructions with the original index, 2.37M with both and 2.23M with the
replacement. Those installations occupied five, six and five stable-memory
pages respectively after seeding. For a listing across both publication states
ordered by score, only the schemas retaining the original index supplied a
live continuation; the replacement produced a bounded, terminal top 20.
Choose the schema according to which orders the application promises.
These runs qualify simple stored equality filters. A live expiry predicate
requires its own access-path and budget evidence.

### Owner lookup cost as listing selectivity changes

The same target varies the inclusive ID cutoff while keeping the dataset,
compound index, order, projection and page budgets fixed. SQLite checks the IDs
and tie order. “Eligible” counts all matching rows; the first page returns at
most 20. Each examined index entry fetched one owner row.

| ID cutoff | Eligible | Returned | Candidates / owner fetches | Total IC instructions (millions) | Owner lookup alone (millions, separate probe) |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 20 | 6 | 6 | 129 | 17.57 | 12.80 |
| 60 | 18 | 18 | 129 | 17.60 | 12.80 |
| 100 | 31 | 20 | 87 | 12.31 | 8.89 |
| 130 | 40 | 20 | 80 | 11.35 | 8.20 |

A temporary instrumented Wasm timed four regions inside the shared scanner.
At cutoff 100, traversing the index and reading its owner key took 0.90M
instructions. Building the row key and fetching its bytes from the stable map
took 8.89M. Inspecting row fields and checking the primary identity took 0.47M.
Reconstructing and validating the index entry took 1.46M. The full instrumented
call cost 12.48M, including all four regions, the counters and the rest of the
query. The ordinary call cost 12.31M. Across the four instrumented calls,
owner lookup accounted for 71–72% of measured call instructions.

These are warm reads on this fixture. The sweep changes both matching density
and where matches occur in traversal order. The two cutoffs that exhaust the
range isolate the effect of returning different numbers of matches at the
same fetch count. The instrumented Wasm SHA-256 was
`0e10391822a1d6b93469efc50dbea8bff97c056303346ec93a41d9cd5a80812c`.

### Matching both equality filters in the listing index

The [compound-index experiment](https://github.com/dragginzgame/ic-db/blob/b1af5b983d0ea9906e2800e7a5d0ef9f5b270edb/qualification/experiments/listing-compound-index.patch) adds
`(entry_id, published, score)` to the qualification schema alongside the existing
`(entry_id, score)` index. Both indexes live in the same PocketIC canister and
cover the same 130 documents. Fixing entry and publication state leaves score
and the primary-key suffix in the requested descending order. The ID cutoff
still applies during traversal.

| ID cutoff | Returned | Owner fetches, old → automatic | Old index, M instructions | Automatic, M instructions |
| ---: | ---: | ---: | ---: | ---: |
| 20 | 6 | 129 → 40 | 19.28 | 6.15 |
| 60 | 18 | 129 → 40 | 19.42 | 6.18 |
| 100 | 20 | 87 → 27 | 13.34 | 4.32 |
| 130 | 20 | 80 → 20 | 12.36 | 3.28 |

Automatic selection matched the explicit three-field hint in examined and
fetched counts for every cutoff. At cutoff 100, all 59 page pairs across three
work/output budgets matched SQLite, including ties, empty pages with progress
and retry at a byte boundary. Reads preserved stable memory. Ordinary owner
validation ran on each visited row. Bounded sorting cost 2.21M instructions
for the first 20 at that cutoff and produced a terminal result.

To repeat in a disposable checkout of `b1af5b9`:

```sh
git apply qualification/experiments/listing-compound-index.patch
make m2-listing-costs
```

### Write and storage cost of the additional listing index

Run `make m2-listing-costs` once with the ordinary schema and once with the
experiment above. After the listing checks on 130 documents, each run inserts
document 131, changes its note, score and publication flag in separate calls,
then deletes it. Each timing starts before database open and ends after commit.
Replacements include the application read. A subsequent lookup checks the
stored values or absence outside the timed interval. The driver repeats the
lifecycle three times, reusing the same key. [Individual instruction counts](measurements/0.24.4-listing-index-writes.csv)

| Single-row operation | Ordinary schema, median M instructions | With additional index, median M instructions | Increase |
| --- | ---: | ---: | ---: |
| Insert | 1.404 | 1.991 | 42% |
| Replace note | 1.400 | 1.679 | 20% |
| Replace score | 1.680 | 2.375 | 41% |
| Toggle publication | 1.701 | 2.376 | 40% |
| Delete | 1.874 | 2.113 | 13% |

The note belongs to no index. Replacement still verifies the old index entries
during preparation and leaves each unchanged entry in place. The timings include
all work of the write and can vary with the map layout across rounds.

Both fixtures occupied four 64 KiB stable-memory pages immediately after install.
The ordinary schema occupied five pages after seeding, and the additional index
brought the total to six. Each retained its seeded page count after the final
delete. The added index has 130 non-unique entries. Its encoded key/value payload
is 42 bytes per document (9 header, 17 field components, 8 owner suffix and
8 owner value), or 5,460 logical bytes before storage overhead. Physical growth
reflects page boundaries and the layout of the whole fixture.

Across the two schemas the automatic first page at cutoff 100 saved 7.99M
instructions (12.31M to 4.32M). The corresponding median score replacement
cost an additional 0.69M. These are measurements at this population and filter
distribution. Larger datasets, different write mixes and update batches require
their own comparison.

### Replacing the listing index

The [replacement experiment](https://github.com/dragginzgame/ic-db/blob/v0.26.12/qualification/experiments/listing-replace-index.patch) removes
`(entry_id, score)` and assigns the document reference to
`(entry_id, published, score)`. Apply it on top of the compound-index patch
in a disposable `v0.26.12` checkout and run `make m2-listing-costs`. Other fixture indexes
stay in place. All three schemas used the same 130 documents and the same
automatic queries. At ID cutoff 100, both listings request the top 20 by
descending score and descending ID.

| Listing indexes | Published only, fetches / M instructions | Both states, fetches / M instructions | Both states, next page | Seeded stable pages |
| --- | ---: | ---: | --- | ---: |
| Original | 87 / 12.31 | 28 / 4.30 | Live cursor | 5 |
| Original and wider | 27 / 4.32 | 28 / 4.79 | Live cursor | 6 |
| Wider only | 27 / 4.26 | 100 / 2.71 | Terminal top 20 | 5 |

With publication fixed, the wider index puts all matching scores in order.
Across publication states it orders documents by publication first. The
planner used the bounded sort to produce SQLite's global top 20. With a
one-candidate work limit this returned `Limit`. With the original index present,
the next cursor page also matched SQLite. The explicit hint naming the removed
index returned `InvalidQuery`.

The wider index retains the leading entry ID needed for restricted deletion.
The replacement schema accepted the setup batch that repointed the last
dependent and deleted its former parent. Deletion of a parent with surviving
documents then returned `ReferenceViolation` and preserved stable bytes.
These checks install fresh schemas; they do not qualify migration of existing
data or named-index callers outside this workload.

The wider-only schema used the same number of physical pages as the original
on this dataset. Its median single-row score replacement cost 1.73M instructions
(original 1.68M, both 2.38M). Toggling publication cost 2.23M (original 1.70M,
both 2.37M). The [write samples](measurements/0.24.4-listing-index-writes.csv)
include all three replacement runs.

To reproduce the wider-only case, apply the compound-index patch followed by
the replacement patch in a disposable checkout, run `make m2-listing-costs`,
then reverse the patches in the opposite order.

The native schema-copy suite also exercises the same index replacement on a
populated two-entity fixture. An explicit transition copies the first document,
reopens the checkpoint, copies the remaining three and then copies their parent.
Both allocations refuse ordinary access during the interruption. After bounded
validation and publication, the reopened target contains the same five raw row
keys and values. A fresh cursor pages the published documents in descending
score/ID order, including a score tie; the saved source cursor is refused.
Restricted deletion succeeds only after the batch removes the four dependents.

Run `cargo test --locked -p ic-db --test schema_copy populated_listing_index_replacement`.
The three-schema cost comparisons above each start from a fresh installation.

The installed maintenance suite also exercises this replacement using the
eight-field qualification `Document` and its `Entry` parent. After the first
document is copied, PocketIC installs a Wasm that declares a different
transition version for the same source and target schemas. Resume refuses
with `InvalidTransition`, the listing returns `Maintenance`, and the refused
calls preserve stable memory. Reinstalling the supported Wasm copies exactly
the three remaining documents and the parent. The client attempts a listing
after each bounded validation call until publication admits reads.

A further upgrade reopens the published target. Its listing refuses the saved
source cursor, returns IDs 3 and 1 (tied at score 7), then ID 4. The unpublished
document at score 99 is excluded. Deleting the referenced parent refuses and
the reads and refused delete leave stable memory intact. This probe runs in
`make m3-maintenance` as `listing_index_replacement_crosses_installed_upgrades`.

The companion PocketIC case, `cancelled_listing_index_restores_the_source_cursor_after_upgrade`,
starts cancellation with one target entry removed per message. At that point the
source cursor gets `Maintenance` and attempts to resume copying get
`InvalidTransition`. An executable declaring a different transition version
also refuses to advance cleanup. After restoring the supported executable, the
driver attempts the original cursor after each cleanup chunk. Its first successful
read returns the remaining document, ID 4, and finishes enumeration. A further
upgrade preserves that result and the discarded target still refuses ordinary
access. This covers cancellation before publication with the source frozen
throughout copying and cleanup.

### Primary page lookahead on Storage 0.80.3

Run `make m2-primary-pages` to install the measurement canister in PocketIC. The driver follows the primary page token over 24 binary objects and checks every ID, payload byte, terminal token and the stable memory image. It repeats after upgrade.

Both comparison arms used crates.io Storage 0.80.3. Only the full-page continuation probe changed from reading the next entry to reading its key. The table gives post-open IC instructions on freshly installed canisters with a page limit of eight.

| Workload | Entry probe | Key probe | Reduction |
|---|---:|---:|---:|
| First page, 8-byte payloads | 118,288 | 117,627 | 0.56% |
| First page, 1 KiB payloads | 359,802 | 333,103 | 7.42% |
| First page, 8-byte payloads followed by a 1 KiB successor | 143,903 | 117,469 | 18.37% |
| Three pages, all 24 payloads of 1 KiB | 1,032,088 | 977,813 | 5.26% |

At limit 32 the 24-row partial page had identical costs in all three fixtures. All 204 observations passed in each run (old probe upgraded to new, and new probe throughout). The uncompressed measurement Wasm grew from 1,268,102 to 1,268,234 bytes. The timings exclude database open and reply encoding. Charged cycles were unmeasured. Storage separately qualified the direct 0.80.2 to 0.80.3 format-compatible upgrade. [Storage qualification](https://github.com/dragginzgame/ic-storage/blob/63684b6609ca387756552462b2124cbad4535cf2/qualification/README.md#positioned-lookahead-against-published-0802)

### Borrowed key comparison on Storage 0.80.6

Three installed builds of the `m2-bulk-selection` fixture used the same 0.31.2 source directory, release profile and driver. The first used its tagged 0.80.5 lock. The second changed only the active Storage dependency to 0.80.6. The third also supplied `StoreKey::CMP_ENCODED`. Each ran all 15 inputs through repeated fluent lookups, whole-row bulk reads and projected bulk reads, checking output against the same positional oracle.

Post-open instructions for 32 projected lookups with a 64-byte unselected note:

| Keys | 0.80.5 | 0.80.6 | 0.80.6 with borrowed comparison | Reduction vs 0.80.5 |
|---|---:|---:|---:|---:|
| 32 hits | 721,659 | 721,683 | 704,969 | 2.31% |
| Mixed hits and misses | 564,236 | 564,350 | 548,272 | 2.83% |
| Scattered hits | 1,585,821 | 1,585,850 | 1,527,813 | 3.66% |
| Scattered misses | 1,338,891 | 1,339,122 | 1,251,015 | 6.56% |
| One hit repeated | 232,264 | 232,340 | 229,155 | 1.34% |

All 45 final instruction counts fell relative to the tagged build. The uncompressed measurement Wasms were 1,270,541, 1,270,097 and 1,270,007 bytes respectively. Charged cycles were unmeasured.

### List-reference owner checks

A matched PocketIC probe measured the commit of a refused delete after opening the store. Each build seeded 24 Nat64 targets and three owners, each with a secondary index and a list of target IDs. Each refusal returned `ReferenceViolation`, repeated at the same instruction count and preserved the complete stable-memory snapshot. The control assembled all physical index entries from the owner. The candidate decoded the visited target and checked its membership in the owner's list.

| Owner's references | Control instructions | Direct membership instructions |
| --- | ---: | ---: |
| One target | 159,223 | 152,970 |
| 32 entries cycling over 16 targets | 310,976 | 219,603 |
| 32 entries repeating one target | 240,786 | 218,422 |

The dedicated probe grew from 288,511 to 289,311 uncompressed Wasm bytes. In a separate matched `make m2-filter-costs` run including the predicate evaluator extraction, the query-measurements fixture fell from 1,251,250 to 1,250,253 bytes. Its 16 filter cases returned the same results and work counters, with instruction differences from −5 to +28 per call. These measurements cover handler instructions and complete module size. The local fixture sources, Wasm and results are retained under `qualification/target/evidence/list-owner-checks/`.

### Bounded collection, ordered equality prefixes and positional reads

Run `make m2-prefix-reads m2-bulk-selection` with the command-scoped PocketIC
server. The following instructions cover query construction and execution after
opening stable storage, including application-side merging or regrouping.
The prefix fixture holds 256 Nat64-keyed rows with a 128-byte payload and two
nonunique indexes. The driver checks the exact order against an independent
oracle. The bulk fixture uses Document rows with a 64-byte note and compares the
same typed projection at each caller position. Storage version was 0.80.6.

| Installed read | Separate queries or pages | Single call |
|---|---:|---:|
| 256 complete rows, 16 per page | 6,648,993 | 4,889,710 |
| Two event indexes, newest 16, account 0 | 3,650,911 | 1,755,833 |
| Two event indexes, newest 16, account 14 | 3,771,788 | 1,859,309 |
| Two event indexes, both empty | 343,451 | 304,708 |
| Four parent prefixes, restore parent order, 64 rows | 6,199,197 | 6,566,498 |
| Four parent prefixes, restore parent order, 32 rows | 3,349,249 | 3,448,309 |
| Four parent prefixes, all empty | 412,427 | 361,444 |
| 100 distinct projected keys, baseline chunks of 32 | 3,057,267 | 2,905,718 |
| 128 projected positions with repeats and misses, chunks of 32 | 2,129,573 | 1,902,101 |

The event baseline selects IDs from each index, sorts and deduplicates them,
then bulk-fetches winning rows. The parent baseline visits each parent in order.
The merged parent path groups children back into that order. Separate seeks
cost less for populated parent groups in this fixture. A downstream generator
qualification should also compare its serialized snapshot and configuration hash.

A matched rerun of `make m2-prefix-reads` against DB 0.50.2 after unifying
row terminals and making scan sources explicit measured 4,892,281 instructions
for the complete 256-row read (+2,571) and 6,646,331 across its pages (−2,662).
Across the six merged-prefix cases, differences ranged from +13 to +1,993
instructions. The uncompressed fixture grew from 1,019,054 to 1,019,995 bytes.
These figures measure the complete fixture at a fixed schema size.

### Encoded row width

PocketIC, 2026-12-02. Each size starts on a freshly installed release Wasm.
A profile has a Nat64 primary key, a blob, and a trailing Nat64 revision.
The insert constructs the blob inside the measurement. Replace changes the
revision. Each call opens the database. The full point read checks the last
blob byte, and the one-row scan projects the trailing revision. Both return
only scalars to the driver. This isolates engine work from image transport.

| Encoded KiB | Insert instructions | Replace instructions | Full point read instructions | Project revision instructions | Insert cycles | Replace cycles |
|---:|---:|---:|---:|---:|---:|---:|
| 1 | 637,288 | 699,287 | 466,908 | 497,615 | 7,637,560 | 7,699,597 |
| 4 | 714,010 | 997,271 | 540,636 | 568,271 | 7,714,282 | 7,997,581 |
| 16 | 1,181,611 | 2,349,207 | 835,548 | 850,895 | 8,183,902 | 9,351,608 |
| 30 | 1,733,596 | 3,899,799 | 1,179,612 | 1,180,623 | 8,735,887 | 10,902,200 |
| 32 | 2,057,962 | 4,098,512 | 1,308,821 | 1,227,784 | 9,060,253 | 11,100,913 |
| 64 | 3,585,374 | 7,917,008 | 2,255,253 | 2,141,448 | 10,587,746 | 14,919,409 |
| 128 | 5,795,963 | 15,234,479 | 4,068,117 | 3,808,776 | 12,798,335 | 22,236,880 |

The baseline at `f624ffd` used the same fixture with its row and blob limits
set to 32768. At every shared size the revised build used 218 additional
instructions for insert, replace and full read, and 216 for projection.
Write cycles are the canister balance delta over the update. The uncompressed
fixture Wasm measured 379,169 bytes before and 379,120 after.

To reproduce the current measurements from the repository root:

```sh
cargo build --locked --manifest-path qualification/Cargo.toml -p ic-db-records-benchmark-canister --release --target wasm32-unknown-unknown --features row-width
IC_DB_ROW_WIDTH_WASM="$PWD/qualification/target/wasm32-unknown-unknown/release/ic_db_records_benchmark_canister.wasm" IC_DB_ROW_WIDTH_MAX=131072 bash scripts/with-pocketic.sh cargo test --locked --manifest-path qualification/Cargo.toml -p ic-db-m0-rollback-driver --test row_width -- --ignored --nocapture
```

### Index-only primary-key pages

`make m2-prefix-reads` compares `keys()` against `select(|row| row.id).fetch()` after opening the same installed store. Both operations merge two equality indexes, deduplicate owners, order by descending primary key and return up to 16 IDs. The independent oracle checks the returned IDs. The entity contains 256 rows. The two populated requests fetched zero owner rows with `keys()` and 16 with the validated projection.

| Unselected payload | Account | IDs | Key-page instructions | Validated projection instructions |
| --- | ---: | ---: | ---: | ---: |
| 128 B | 0 | 16 | 557,597 | 1,774,803 |
| 128 B | 14 | 16 | 546,683 | 1,881,919 |
| 128 B | 99 | 0 | 305,799 | 306,423 |
| 4 KiB | 0 | 16 | 557,370 | 4,039,778 |
| 4 KiB | 14 | 16 | 545,878 | 3,986,581 |
| 4 KiB | 99 | 0 | 306,180 | 306,804 |

These comparisons measure engine instructions in PocketIC. The payload column excludes other fields and framing. Predicate evaluation on unindexed fields still requires owner reads.

At fixed `retained-host,fluent` operations, the uncompressed entity-growth Wasm gained 2,161 bytes at both 8 entities (402,805 to 404,966) and 32 entities (471,878 to 474,039) compared with `db-v0.52.8`. The matched 8-to-32 slope remained 2,878 bytes per added entity, rounded. Both builds used the same source path, toolchain, qualification lockfile and release profile. This measures shared overhead on an existing caller.
