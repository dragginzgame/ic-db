# IC DB qualification measurements

[Current qualification commands](README.md) · [Product release notes](../CHANGELOG.md)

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

The fixture varies reachable query shapes and entity count. Use the [indexed growth check](README.md#sqlite-reference-and-ic-db-measurements) for the current budget.
