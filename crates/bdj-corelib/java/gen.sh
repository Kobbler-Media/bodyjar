#!/usr/bin/env bash
# Compiles java/src against the natively-built core classes, so a member
# neither side declares is a compile error, and refreshes java/classes if everything compiles.
set -euo pipefail
cd "$(dirname "$0")"
stubs=$(mktemp -d)
out=$(mktemp -d)
trap 'rm -rf "$stubs" "$out"' EXIT
cargo run -q -p bdj-corelib --example dump_corelib -- "$stubs"
find src -name '*.java' -print0 | sort -z | xargs -0 \
    javac -source 8 -target 8 -Xlint:-options -nowarn -g:none \
    -XDstringConcat=inline -bootclasspath "$stubs" -d "$out"
rm -rf classes
mkdir classes
cp -r "$out/." classes
(cd classes && find . -name '*.class' | sed 's|^\./||; s|\.class$||' | LC_ALL=C sort) |
    awk 'BEGIN { print "[" }
         { printf "    (\"%s\", include_bytes!(\"classes/%s.class\")),\n", $0, $0 }
         END { print "]" }' >classes.in
