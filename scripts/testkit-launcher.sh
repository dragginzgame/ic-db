#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd -P)"
exec bash "$root/vendor/toko-tooling/scripts/dev/install-rust-tools.sh" \
  --consumer "$root" --package ic-testkit --version 0.111.0 \
  --bin ic-testkit-server --profile release --features cli "$@"
