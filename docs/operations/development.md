# Developing and releasing IC DB

## Development

The [toolchain](../../rust-toolchain.toml) pins Rust and the [workspace manifest](../../Cargo.toml) pins Toko Tooling. Read [AGENTS.md](../../AGENTS.md)
and [TOKO-TOOLING.md](../../TOKO-TOOLING.md). Common scripts live in `vendor/toko-tooling/`;
upstream reference documentation stays upstream.

```sh
make install-tools
make tools-check
make toko-tooling-check
make clippy
make docs-check
```

`make help` lists the focused checks. `make ci` is the aggregate native library gate;
passing it does not qualify a database. The configured Linux and macOS CI jobs
run it on GitHub. These checks do not certify a production database.

CI uses explicit per-job and per-step time budgets. Five successful main runs
reviewed on 2026-11-17 establish the current baseline (queue time excluded):

| Job | Observed maximum | Job budget | Tool setup / qualification budgets |
| --- | --- | --- | --- |
| Secrets | 7 seconds | 10 minutes | Scanner install 2 minutes; scan 2 minutes |
| Linux | 2m10s | 20 minutes | 5 / 5 minutes |
| Apple Silicon macOS | 3m18s | 25 minutes | 8 / 6 minutes |

Checkout is bounded to 2 minutes, compiler preparation to 3 minutes. Shorter
work-step limits leave time for failure status, artifact upload and cleanup before
the job deadline. Status records list step outcomes, their budgets and whether
sanitized setup excerpts are available; an interrupted setup process may not
finish collecting its excerpt. Upload/report steps are bounded too. Hard job
termination or runner loss cannot guarantee an artifact; GitHub's runner log
remains the fallback. These limits bound hangs, not successful-run performance.
The workflow runs native scaffold checks, not the separately selected PocketIC
release qualification. Preserve this distinction when revisiting the budgets.

Timing sources: [run 48](https://github.com/dragginzgame/ic-db/actions/runs/43975586559),
[run 46](https://github.com/dragginzgame/ic-db/actions/runs/43946175012),
[run 44](https://github.com/dragginzgame/ic-db/actions/runs/43933647974),
[run 41](https://github.com/dragginzgame/ic-db/actions/runs/43909172411),
[run 39](https://github.com/dragginzgame/ic-db/actions/runs/43893625554).
These predate the pending setup-diagnostic wrapper; retain headroom and reassess
after hosted runs of the changed workflow. GitHub documents
[step and job timeouts](https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-syntax#jobsjob_idstepstimeout-minutes).

Compiler, tool and scanner setup failures retain sanitized diagnostics for seven
days, linked from the job summary. The wrapper uses Toko Tooling’s core-Perl setup diagnostic helper before tool setup;
it preserves the original exit status and reports collection/upload failures
separately. It keeps a bounded output tail and at most ten selected attempt logs,
including hidden attempt directories, from the job-local tool/asset roots.
Symlinks, configs, binaries and environment dumps are excluded. Each excerpt is
limited to 32 KiB/100 lines, with oversized lines/logs explicitly omitted; total
retained text stays below 768 KiB. Known credential fields, token patterns, private
key blocks and sensitive environment values are removed before printing/upload.
Raw logs are never uploaded. No general guarantee can be made for arbitrary
unlabelled secrets in third-party output.

Run `perl scripts/tests/ci-setup.t` for the offline failure-path regression and
`actionlint .github/workflows/ci.yml` for workflow validation. These checks prove
local collection/status behavior, not hosted artifact upload or retrieval.

For tooling updates, change the exact Cargo pin, run
`make deps-update DEPENDENCY_PACKAGE=toko-tooling`, then
`make toko-tooling-preview` and `make toko-tooling-update`. Check the resulting
lock and snapshot together. `make install-hooks` enables the stock format hook.

Use `toko-cloc` for source counts, or `toko-cloc --manifest qualification/Cargo.toml`
for the experiments alone. Toko Tooling 0.43 replaces `make cloc`. Install its
checkout-selecting launcher once on your user PATH:

```sh
mkdir -p "$HOME/.local/bin"
install -m 755 vendor/toko-tooling/scripts/dev/toko-cloc "$HOME/.local/bin/toko-cloc"
```

Keep `~/.local/bin` on `PATH`; the launcher uses the current checkout's installed reporter.

IcyDB and Canic remain separate; there is no path dependency on either repository.

## Public releases

The **db** group versions `ic-db-macros`, `ic-db` and `ic-db-cli` together. The **explorer** group versions and publishes only `ic-db-explorer`. Each has a ledger under [releases/db](../../releases/db/CHANGELOG.md) or [releases/explorer](../../releases/explorer/CHANGELOG.md). The original unprefixed tags remain historical DB releases. New releases use annotated `db-vX.Y.Z` and `explorer-vX.Y.Z` tags.

From clean committed source, select a group explicitly. Omitting the group selects DB. The batch publishes the selected crates after source and tag delivery.

```sh
make RELEASE_GROUP=db release-patch
make RELEASE_GROUP=explorer release-patch
```

The Explorer manifest already selects initial version 0.1.0. Its first publication uses the verified annotated `explorer-v0.1.0` tag and `make RELEASE_GROUP=explorer publish`. Subsequent patch releases advance from that version. See the [Explorer package guide](../../crates/ic-db-explorer/README.md).

For a rehearsal use `make publish-check`. If an upload stops partway, inspect
the retained publication evidence and registry versions before publishing a
missing crate with `make publish PACKAGE=<crate-name>`. Creating the GitHub prerelease is a
separate delivery step after tag verification.

The release metadata editor is the explicitly prepared IC Build 0.84.1 tool.
Validation logs and the shared runner's recovery state remain local; generated
Wasm/server assets are not shipped as a portable production binary. Build the
fixture CLI from the source checkout with `make m0-setup` and `make db`.

### Validation scope and recovery

Development selects the affected check: docs use `make docs-check`, native engine
changes use the relevant Cargo test, and storage/upgrade changes select their
installed probe from the qualification guide. Release orchestration changes run
`make release-adapter-test`; CI includes it alongside the native checks. This is
consumer wiring qualification, not the upstream tooling test suite.

Tooling adoption checks the published snapshot against both Cargo locks with
`make toko-tooling-check`, admits prepared tools and exercises changed local
callers. Testkit adoption additionally runs the driver's focused Clippy and
server/terminal checks after explicit `make m0-setup`. Setup verifies the installed
simulator with Testkit or downloads it on a fresh installation. An invalid installed
binary fails verification. Launcher lifetime changes
select the ignored idle regression. These are development checks, not a release
or publication request. Generic Tooling and Testkit regression suites stay upstream.

The single product release includes the engine and macros. Their generated code,
fixture schemas, two Cargo locks and native/Wasm feature combinations make a
file-extension-based reduced release unsafe. Keep this complete selected roster
until narrower input/guarantee mappings are qualified. CLI-only development can
use focused checks; that does not make the release gate optional. Independent
performance/comparison workloads remain explicitly selected.

| Phase / owner | Actual checks and guarantees | Inputs / trigger |
| --- | --- | --- |
| Fresh admission / shared runner + local adapter | Clean source, branch/remote/public visibility, changelog and exact saved release intent | Every release and relevant recovery hook; no setup effects in preflight |
| Preparation / `release-setup` | Locked fetch for both workspaces; `install-tools`, `release-tools`, `m0-setup` | Once per validation attempt; failure withholds the validation gate |
| Native/target lint / `release-lint` | Root `clippy`; native Explorer server, driver and schema targets; qualification Wasm libraries; fault, maintenance-v2, maintenance-faults and retained-console features | Product, macro/generated schema and qualification source; both locks, compiler, flags and selected toolchain |
| Native contracts / shared logger | `tools-check`, `fmt-check`, `test` (engine/macros with build feature), `doc`, `docs-check`, `m0-contracts` (numeric keys, schema identity and application Wire contracts) | Each release; tools/source/docs and both workspace inputs |
| Installed M0 / fixture owners | `m0-core`: one artifact/session, entrypoints + rollback + batch + reads; separate `m0-aggregation` and `m0-maintenance` variants | Message boundaries, final-state constraints, pages, revision invalidation and interrupted migration; fixture source/features, server and compiler |
| Installed product / fixture owners | `m1-records-wasm`, `m1-commit-failures`, `m3-maintenance-wasm` (including `m3-jobs`), `m3-cli` | Generated types, product rollback, copy/cancel/publish/reclaim, retained jobs and CLI/terminal composition; exact built artifacts and native callers |
| Version/delivery / shared runner + IC Build | Both lockfiles and the version-specific macro-pin exception in one metadata transaction, exact source diff, commit/tag/remote verification | After successful validation, or the recorded metadata/delivery recovery phase; follow verified tag delivery with `make publish` |
| Hosted CI | Secret scan once; `make ci` on Linux x86-64 and Apple Silicon macOS | Main-branch pushes and pull requests; independent hosted evidence, not a reason to repeat that whole matrix locally |

Required stages execute once per attempt, fail fast, and retain raw logs plus
`timings.tsv` under `target/release-validation/<source>/validation.*`. Preparation
and locked validation have separate directories. An earlier pass is invalidated
before a new verification attempt; only complete success creates its source receipt.
Missing, changed or symlinked receipts refuse version preparation. Source and
destination checks still run after validation and at delivery boundaries.

If validation or evidence finalization fails, repair that failure first. This
adapter does not admit partial-stage reuse: retrying validation reruns preparation
and the complete roster, with a new log directory. Old logs are diagnostic evidence,
not permission to skip a stage. If no saved post-validation plan exists, retry the
original release command. After validation saved a plan, use `make release-resume
VERSION=X.Y.Z` for the exact attempt; metadata/delivery recovery repeats fresh
admission without running setup or database validation again. Changed source,
toolchain or validation configuration requires a fresh validation attempt, not
manual receipt editing. Uncertain pushes retain the shared runner's reconciliation
and remote identity checks.

`scripts/tests/release.t` has 63 passing assertions using the actual adapter,
shared logger, phase runner and Make recipes in a disposable repository. It checks
fail-fast, failure-log/timing retention, evidence-finalization failure, complete
retry, receipt refusal, source drift, all four M0 binaries, failed artifact builds
and native server/driver lint selection. The runner witness reaches a deliberately refusing
metadata owner, retains the `prepare` phase, and resumes it without setup or
validation. Changed visibility or a tampered receipt refuses that resume. Remote
observations, version selection, expensive leaves and metadata effects are
substituted; it creates no release commit/tag and forbids pushing. Generic runner
and metadata-transaction qualification remain with their shared owners.

Local Linux qualification on 2026-11-17 also ran all five installed tests from the
four M0 binaries through one real Testkit 0.109.0/PocketIC session, then through
four separate sessions. Both passed with the same retained pre-cutover Wasm
(`7c683c4f258c81e788399b9c8d01359d29e8c84b290d481a1af1f519cee12fe0`).

| Observation | Elapsed wall time | Scope |
| --- | ---: | --- |
| One server session / all four binaries | 8.71 s | Five installed tests; prepared tools and compiled driver |
| Four server sessions / one binary each | 20.49 s | Same five tests and retained Wasm; prepared tools and compiled driver |
| Runner fixture / complete validation through metadata refusal | 0.675 s | Three phases; expensive work and remote effects substituted |
| Runner fixture / metadata resume | 0.197 s | One phase; fresh admission, no setup or validation |

These are single local orchestration observations, not IC instruction/cycle
savings, cold-install measurements or whole-release speedups. Logs, timings,
artifact/lock identities and source observations are retained under
`qualification/target/evidence/release-flow/`; launcher evidence is under
`qualification/target/evidence/testkit/`. The initial sandbox startup refusal is
retained separately from the successful loopback-server runs. Hosted macOS
qualification remains CI-owned.

This closes the release-wiring qualification independently of the Storage port.
Release qualification builds fresh Wasm with the selected Storage supplier.
