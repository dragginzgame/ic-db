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

Use `make help` to select a focused check. On main-branch pushes and pull requests,
CI runs the secret scan and runs `make ci` on Linux and Apple Silicon macOS.
The Make target checks native code, formatting, documentation, schema ownership
and the release adapter. Installed PocketIC qualification runs separately.
The [workflow](../../.github/workflows/ci.yml) defines the job and step timeouts.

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

For tooling updates, change the exact Toko Tooling pin in both the product and
qualification workspace manifests, run
`make deps-update DEPENDENCY_PACKAGE=toko-tooling`, then
`make toko-tooling-preview` and `make toko-tooling-update`. Run
`make toko-tooling-check` to verify both locks and the installed snapshot.
`make install-hooks` enables the stock format hook.

Use `toko-cloc` for source counts, or `toko-cloc --manifest qualification/Cargo.toml`
for the experiments alone. Install its
checkout-selecting launcher once on your user PATH:

```sh
mkdir -p "$HOME/.local/bin"
install -m 755 vendor/toko-tooling/scripts/dev/toko-cloc "$HOME/.local/bin/toko-cloc"
```

Keep `~/.local/bin` on `PATH`; the launcher uses the current checkout's installed reporter.

IcyDB and Canic remain separate; there is no path dependency on either repository.

## Public releases

The **db** group versions `ic-db-macros`, `ic-db` and `ic-db-cli` together. The **explorer** group versions and publishes only `ic-db-explorer`. Each has a ledger under [releases/db](../../releases/db/CHANGELOG.md) or [releases/explorer](../../releases/explorer/CHANGELOG.md). The original unprefixed tags remain historical DB releases. New releases use annotated `db-vX.Y.Z` and `explorer-vX.Y.Z` tags.

Start a release from clean committed source after authorization for the selected group.
For a DB patch use `make RELEASE_GROUP=db release-patch` (`db` is the default).
For an Explorer patch use `make RELEASE_GROUP=explorer release-patch`.
Each command captures one batch, delivers its source and annotated tag, then
publishes the selected packages. For a publication rehearsal, use `make publish-check` for DB or
`make RELEASE_GROUP=explorer publish-check` for Explorer.
See the [Explorer package guide](../../crates/ic-db-explorer/README.md#standalone-crate)
for the bundled assets and archive check.

### Validation scope and recovery

For development, run the checks that exercise the changed behavior.
Use `make docs-check` for local document paths, the relevant Cargo tests for
engine changes and the [qualification guide](../../qualification/README.md) for
installed storage or upgrade probes. After orchestration changes, run
`make release-adapter-test` to exercise the local hooks, failure handling and
saved phases in a disposable repository.

For Toko Tooling adoption, run `make toko-tooling-check` for both lockfiles,
verify the prepared tools and exercise any changed callers. For Testkit adoption,
also run the driver's focused Clippy and server/terminal checks after
`make m0-setup`. Setup verifies the installed simulator or downloads it on a
fresh installation. Changes to launcher lifetime also require the idle regression.

Release verification follows the group selected by the [release adapter](../../scripts/release.sh).

| Group | Verification in the release batch |
| --- | --- |
| DB | `release-setup` prepares both locked workspaces, tools and PocketIC. The gate runs lints, formatting, native tests, docs, M0 contracts and installed M0, record, commit-failure, maintenance and CLI checks. |
| Explorer | `release-tools`, `fmt-check` and `explorer-package-check` verify the tooling, formatting and publishable Explorer archive. |

Both groups verify the source, destination and selected changelog before delivery.
The runner retains DB validation logs under `target/release-validation/<source>/`
and Explorer logs under `target/release-validation/explorer/<source>/` in the
batch checkout. Only a complete gate creates the verified-source receipt.
A failed gate runs again in full. After verification, the runner can resume the
saved metadata or delivery phase against the same source.

For an interrupted batch, use its printed ID in the original checkout:

```sh
make release-batch-status BATCH=batch-XXXXXXXX
make release-batch-resume BATCH=batch-XXXXXXXX
```

If the saved phase is `publishing`, check every selected package version in the
registry against the tagged source and the candidate checkout's publication
receipts. If only some packages were published, publish the missing ones from
that verified checkout. For example, if only the DB CLI is missing, run
`make RELEASE_GROUP=db publish PACKAGE=ic-db-cli`.
Once all selected packages are confirmed, resume the batch with
`PUBLICATION_RESULT=published`. Use `PUBLICATION_RESULT=not-published` only
after confirming that the publication did not occur. Keep the saved batch and
its evidence until reconciliation is complete.
