#!/usr/bin/env bash
# Explicit record comparisons or entity growth; no implicit release/CI selection.
set -euo pipefail
cd "$(dirname "$0")/.."
workload="${1:-query-matrix}"
variants=(records-benchmark)
case "$workload" in
    fluent)
        default_features=fluent-workload
        evidence="$PWD/qualification/target/evidence/fluent-workload"
        test_name=records_workload
        ;;
    keyset)
        default_features=keyset-workload
        evidence="$PWD/qualification/target/evidence/keyset-workload-02313"
        test_name=records_workload
        ;;
    aggregate)
        default_features=aggregate-workload
        evidence="$PWD/qualification/target/evidence/aggregate-workload"
        test_name=records_workload
        ;;
    ranked-listing)
        default_features=ranked-listing
        evidence="$PWD/qualification/target/evidence/ranked-listing"
        test_name=ranked_listing
        ;;
    query-matrix)
        default_features=query-matrix
        evidence="${IC_DB_QUERY_MATRIX_DIR:-$PWD/qualification/target/evidence/query-matrix}"
        test_name=query_matrix
        export IC_DB_QUERY_MATRIX_DIR="$evidence"
        ;;
    exists)
        default_features=exists-workload
        evidence="${IC_DB_QUERY_MATRIX_DIR:-$PWD/qualification/target/evidence/exists-workload}"
        test_name=query_matrix
        export IC_DB_QUERY_MATRIX_DIR="$evidence"
        ;;
    count-paths)
        default_features=count-profile
        evidence="${IC_DB_COUNT_EVIDENCE_DIR:-$PWD/qualification/target/evidence/count-paths}"
        test_name=query_matrix
        export IC_DB_QUERY_MATRIX_DIR="$evidence"
        ;;
    aggregate-paths)
        default_features=query-matrix
        evidence="${IC_DB_QUERY_MATRIX_DIR:-$PWD/qualification/target/evidence/aggregate-paths}"
        test_name=query_matrix
        export IC_DB_QUERY_MATRIX_DIR="$evidence"
        ;;
    count)
        default_features=count-workload
        evidence="${IC_DB_COUNT_EVIDENCE_DIR:-$PWD/qualification/target/evidence/count-workload}"
        test_name=records_workload
        ;;
    count-profile)
        default_features=count-profile
        evidence="${IC_DB_COUNT_EVIDENCE_DIR:-$PWD/qualification/target/evidence/count-profile}"
        test_name=records_workload
        ;;
    growth)
        default_features=''
        evidence="$PWD/qualification/target/evidence/entity-growth"
        variants=(entities-1 entities-8 entities-32 retained-1 retained-8 retained-32)
        test_name=entity_growth
        ;;
    queries)
        default_features=retained-host
        evidence="${IC_DB_QUERY_GROWTH_DIR:-$PWD/qualification/target/evidence/query-growth}"
        variants=(direct direct-entities direct-32 one one-8 one-32 shapes entities shapes-32 two-indexes maps planner-probes)
        test_name=query_growth
        ;;
    *) printf 'Expected ranked-listing, fluent, keyset, aggregate, aggregate-paths, query-matrix, exists, count-paths, count, count-profile, growth or queries workload\n' >&2; exit 2 ;;
esac
export IC_DB_RECORDS_WORKLOAD="$workload"
mkdir -p "$evidence"
if [[ "$test_name" == query_matrix ]]; then
    cp qualification/Cargo.lock "$evidence/Cargo.lock"
fi
rustc -Vv > "$evidence/compiler.txt"
git rev-parse HEAD > "$evidence/source-commit.txt"
git status --short > "$evidence/source-status.txt"
git diff --binary HEAD > "$evidence/source.diff"
git ls-files -z --cached --others --exclude-standard -- \
    Cargo.toml Cargo.lock rust-toolchain.toml .cargo crates qualification scripts Makefile |
    while IFS= read -r -d '' input; do
        # An intentional tracked deletion is captured by source.diff, not hashed
        # as if the old path still existed. Other unreadable inputs must fail.
        if [[ ! -e "$input" && ! -L "$input" ]] &&
            [[ "$(git diff --name-only --diff-filter=D HEAD -- "$input")" == "$input" ]]; then
            printf 'Recorded deletion in source.diff: %s\n' "$input" >&2
        else
            shasum -a 256 -- "$input"
        fi
    done > "$evidence/source-sha256.txt"
printf 'RUSTFLAGS=%s\nCARGO_ENCODED_RUSTFLAGS=%s\n' \
    "${RUSTFLAGS-}" "${CARGO_ENCODED_RUSTFLAGS-}" > "$evidence/build-environment.txt"

for variant in "${variants[@]}"; do
    package="ic-db-$variant-canister"
    build_features="$default_features"
    if [[ "$workload" == growth ]]; then
        package=ic-db-entity-growth-canister
        count="${variant##*-}"
        if [[ "$count" != 1 ]]; then
            build_features="entities-$count"
        fi
        if [[ "$variant" == retained-* ]]; then
            build_features="${build_features:+$build_features,}retained-host"
        fi
    fi
    if [[ "$workload" == queries ]]; then
        package=ic-db-entity-growth-canister
        case "$variant" in
            two-indexes) build_features+=,second-index ;;
            direct-entities) build_features+=,entities-8 ;;
            direct-32) build_features+=,entities-32 ;;
            one) build_features+=,fluent ;;
            one-8|one-32) build_features+=",fluent,entities-${variant##*-}" ;;
            shapes) build_features+=,fluent-shapes ;;
            planner-probes) build_features+=,planner-probes ;;
            maps) build_features+=,fluent-maps ;;
            entities) build_features+=,fluent-shapes,entities-8 ;;
            shapes-32) build_features+=,fluent-shapes,entities-32 ;;
        esac
    fi
    cargo tree --manifest-path qualification/Cargo.toml --locked -p "$package" \
        --features "$build_features" \
        --target wasm32-unknown-unknown -e normal,build --format '{p} features=[{f}]' \
        > "$evidence/$variant-features.txt"
    artifact="$(bash scripts/build-qualification-wasm.sh "$evidence/$variant-build.jsonl" \
        "${package//-/_}" "$package" --features "$build_features")"
    cp "$artifact" "$evidence/$variant.wasm"
done

export IC_DB_RECORDS_BENCHMARK_WASM="$evidence/records-benchmark.wasm"
export IC_DB_ENTITY_GROWTH_DIR="$evidence"
export IC_DB_QUERY_GROWTH_DIR="$evidence"
bash scripts/with-pocketic.sh cargo test --manifest-path qualification/Cargo.toml --locked -p ic-db-m0-rollback-driver \
    --test "$test_name" -- --nocapture 2>&1 | tee "$evidence/results.log"
