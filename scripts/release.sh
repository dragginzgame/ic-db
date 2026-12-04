#!/usr/bin/env bash
# Public source releases. Shared tooling owns version edits, Git effects and recovery.
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="$PWD/.tools/host/bin:$PATH"
shared="$PWD/vendor/toko-tooling/scripts/ci"
installer="$PWD/vendor/toko-tooling/scripts/dev/install-rust-tools.sh"
export CARGO_RELEASE_METADATA_MAX_BYTES=8388608
source scripts/release-metadata.sh

group=${RELEASE_GROUP:-db}
ledger="releases/$group/CHANGELOG.md"
case "$group" in
    db)
        primary=ic-db
        release_files=(Cargo.toml Cargo.lock "$ledger" ci/dependency-pinning-exceptions.json qualification/Cargo.toml qualification/Cargo.lock)
        ;;
    explorer)
        primary=ic-db-explorer
        release_files=(Cargo.toml Cargo.lock "$ledger" crates/ic-db-explorer/Cargo.toml crates/ic-db-explorer-desktop/Cargo.toml qualification/Cargo.toml qualification/Cargo.lock)
        ;;
    *) echo "Unknown release group: $group" >&2; exit 2 ;;
esac

metadata_check() {
    bash "$shared/cargo-release-metadata.sh" check "$primary" || return
    [[ "$group" == db ]] || return 0
    select_metadata_editor || return
    check_local_release_metadata
}

verified_source() {
    local receipt
    [[ "${RELEASE_SOURCE:-}" =~ ^[0-9a-f]{40}$ ]] || return 1
    receipt="$(git rev-parse --git-path "release-state/$primary/$RELEASE_SOURCE.verified")"
    [[ -f "$receipt" && ! -L "$receipt" ]] || return 1
    [[ "$(cat "$receipt")" == "$RELEASE_SOURCE" ]] || return 1
}

case "${1:-}" in
    release-version)
        bash "$shared/cargo-release-group.sh" version "$group" "$primary"
        ;;
    release-files)
        printf '%s\0' "${release_files[@]}"
        ;;
    release-preflight)
        bash "$shared/check-release-source.sh"
        awk -v version="${RELEASE_VERSION:?}" '/^## / {
            found = ($0 == "## [" version "]" || $0 == "## [" version "] - Unreleased")
            exit
        } END { exit !found }' "$ledger" || {
            echo "Expected a prepared changelog entry for $RELEASE_VERSION in the selected ledger." >&2
            exit 1
        }
        [[ "${RELEASE_REMOTE:?}" == origin && "${RELEASE_BRANCH:?}" == main ]] || exit 1
        [[ "$(git remote get-url --push origin)" == https://github.com/dragginzgame/ic-db.git ]] || exit 1
        [[ "$(gh repo view dragginzgame/ic-db --json visibility --jq .visibility)" == PUBLIC ]] || exit 1
        bash "$shared/check-release-changelog.sh" "$RELEASE_VERSION" "$RELEASE_PREVIOUS" "$RELEASE_DATE" "$ledger"
        ;;
    release-verify)
        [[ "${RELEASE_SOURCE:?}" =~ ^[0-9a-f]{40}$ ]] || exit 1
        receipt="$(git rev-parse --git-path "release-state/$primary/$RELEASE_SOURCE.verified")"
        # A failed recheck must not leave an earlier whole-gate pass admissible.
        rm -f -- "$receipt"
        [[ "$(git rev-parse HEAD)" == "${RELEASE_SOURCE:?}" ]] || exit 1
        bash "$shared/check-release-source.sh"
        if [[ "$group" == explorer ]]; then
            VALIDATION_REPOSITORY_ROOT="$PWD" \
              VALIDATION_LOG_DIR="$PWD/target/release-validation/explorer/$RELEASE_SOURCE" \
              bash "$shared/run-validation-targets.sh" --fail-fast release-tools fmt-check explorer-package-check
        else
            printf '%s\n' 'Running the complete IC DB gate; partial prior passes are diagnostics, not reusable proof.'
            printf '%s\n' 'Validation failure reruns this gate; saved post-validation attempts resume their recorded phase.'
            # Preflight is repeated by the shared runner before metadata preparation.
            # Prepare once here; a later metadata retry only repeats fresh admission.
            VALIDATION_REPOSITORY_ROOT="$PWD" \
              VALIDATION_LOG_DIR="$PWD/target/release-validation/$RELEASE_SOURCE" \
              bash "$shared/run-validation-targets.sh" --fail-fast release-setup
            # The shared logger retains failure logs; each gate executes once, in order.
            VALIDATION_REPOSITORY_ROOT="$PWD" \
              VALIDATION_LOG_DIR="$PWD/target/release-validation/$RELEASE_SOURCE" \
              bash "$shared/run-validation-targets.sh" --fail-fast \
              tools-check release-lint fmt-check test doc docs-check m0-contracts \
              m0-core m0-aggregation m0-maintenance \
              m1-records-wasm m1-commit-failures m3-maintenance-wasm m3-cli
        fi
        bash "$shared/check-release-source.sh"
        [[ "$(git rev-parse HEAD)" == "$RELEASE_SOURCE" ]] || exit 1
        receipt="$(git rev-parse --git-path "release-state/$primary/$RELEASE_SOURCE.verified")"
        mkdir -p "$(dirname "$receipt")"
        printf '%s\n' "$RELEASE_SOURCE" > "$receipt"
        ;;
    release-prepare-version)
        verified_source
        select_metadata_editor
        # shellcheck source=vendor/toko-tooling/scripts/ci/release-metadata-transaction.sh
        source "$shared/release-metadata-transaction.sh"
        if [[ "$group" == explorer ]]; then
            bash "$shared/cargo-release-group.sh" prepare explorer "$primary"
        else
            release_metadata_prepare "${TMPDIR:-/tmp}/ic-db-release-metadata.XXXXXX" \
            render_release_metadata metadata_check "${release_files[@]}"
        fi
        make fmt-check
        ;;
    release-prepared-check|release-commit-check)
        verified_source
        metadata_check
        allowed=()
        for file in "${release_files[@]}"; do allowed+=(--allow "$file"); done
        bash "$shared/check-release-source.sh" "${allowed[@]}"
        git diff --exit-code "$RELEASE_SOURCE" -- . "${release_files[@]/#/:!}"
        if [[ "$1" == release-commit-check ]]; then
            git diff --exit-code
        fi
        ;;
    release-committed-check|release-tagged-check|release-push-check)
        verified_source
        [[ "$(git rev-parse "${RELEASE_COMMIT:?}^")" == "$RELEASE_SOURCE" ]] || exit 1
        git diff --exit-code "$RELEASE_SOURCE" "$RELEASE_COMMIT" -- . "${release_files[@]/#/:!}"
        metadata_check
        if [[ "$1" == release-push-check ]]; then
            [[ "$(gh repo view dragginzgame/ic-db --json visibility --jq .visibility)" == PUBLIC ]] || exit 1
        fi
        ;;
    *) echo 'unknown release hook' >&2; exit 2 ;;
esac
