#!/usr/bin/env bash
# The VM, class library and platform tests with a garbage collection at every safepoint, so
# that a reference nothing keeps alive fails at once. Debug builds only.
set -euo pipefail
cd "$(dirname "$0")/.."
export BODYJAR_VM_COLLECT_ALWAYS=1
for crate in bdj-vm bdj-corelib bdj-platform; do
  start=$SECONDS
  cargo test --no-fail-fast -p "$crate"
  echo "stress: $crate took $((SECONDS - start)) s"
done
