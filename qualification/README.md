# Database qualification

Run these commands from the repository root. The private qualification workspace contains the schema fixtures, test canisters and drivers. Its [lockfile](Cargo.lock) records the supplier versions.

## Current commands

| What you want to check | Command |
| --- | --- |
| Numeric keys, schema identity, codec and adapter contracts on the host | `make m0-contracts` |
| Prepare PocketIC for installed tests | `make m0-setup` |
| Record writes, reads and upgrades | `make m1-records` |
| Atomic rollback on injected failures | `make m1-commit-failures` |
| Fluent query pages and retained aggregate jobs | `make m2-queries m2-jobs` |
| Fixture CLI selectors and aggregates | `make m2-cli` |
| Schema copy, validation, cancellation and cutover | `make m3-maintenance` |
| Mixed writes, upgrade and schema copy in a mounted host | `make m4-lifecycle` |

## SQLite reference and IC DB measurements

| What you want to measure | Command |
| --- | --- |
| Native result agreement with SQLite | `make m2-sqlite-reference` |
| Installed listing, sort and ranking costs with SQLite result checks | `make m2-listing-costs m2-sort-costs m2-ranked-listing` |
| IC DB query results and handler instructions across query shapes | `make m2-query-matrix` |
| Reachable Wasm bytes per entity from 8 to 32, plus eight fluent shapes at 128 entities and the 256-entity store limit | `make m4-indexed-growth` |

The native comparison runs without a simulator. Prepare PocketIC once with `make m0-setup` before running installed workloads. The query matrix checks independently calculated results and records handler instructions in `queries.csv`. SQLite is the external database reference. Use installed instruction and cycle measurements to assess IC execution costs.

[Workloads and measured limits](measurements.md) · [Write envelope](measurements.md#maximum-write-envelope) · [Entity growth](measurements.md#controlled-entity-growth) · [Query composition](measurements.md#controlled-fluent-composition)
