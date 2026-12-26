#!/bin/sh
# Recompile the fixture against the platform's own API classes. Needs a JDK on PATH.
set -eu
cd "$(dirname "$0")"
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
cargo run -q -p bdj-platform --example dump_classes -- "$scratch"
rm -rf classes
mkdir -p classes
javac --release 8 -Xlint:-options -cp "$scratch" -d classes src/fx/*.java
