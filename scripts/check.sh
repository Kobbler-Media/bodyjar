#!/usr/bin/env bash
# Build, lint and test, plus a check that nobody's own paths got in.
set -euo pipefail
cd "$(dirname "$0")/.."
if git grep -InE '(^|[^A-Za-z0-9_$])/(mnt|media|Users|home/[^/"]+/(dev|Android|\.[a-z]+))/' -- ':!scripts/check.sh'; then
  echo "a path of one machine; use an environment variable" >&2
  exit 1
fi
cargo build --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
scripts/stress.sh
