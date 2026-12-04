#!/usr/bin/env bash
# Print the one matching Wasm path. Retain Cargo's messages at the supplied log.
set -euo pipefail
log=$1
target=$2
package=$3
shift 3
mkdir -p "$(dirname "$log")"
cargo build --manifest-path qualification/Cargo.toml --locked -p "$package" \
    --target wasm32-unknown-unknown --release --message-format=json-render-diagnostics "$@" > "$log"
jq -ers --arg target "$target" -f scripts/wasm-artifact.jq "$log"
