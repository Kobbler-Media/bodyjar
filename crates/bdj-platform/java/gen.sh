#!/usr/bin/env bash
# Compiles java/src against the core classes and the platform's table-built
# ones, and refreshes java/classes.
set -euo pipefail
cd "$(dirname "$0")"
stubs=$(mktemp -d)
trap 'rm -rf "$stubs"' EXIT
cargo run -q -p bdj-platform --example dump_classes -- "$stubs"
sed -n 's/^    ("\(.*\)", include.*/\1/p' classes.in | while IFS= read -r name; do
    rm -f "$stubs/$name.class"
done
cargo run -q -p bdj-corelib --example dump_corelib -- "$stubs"
mkdir "$stubs/out"
find src -name '*.java' -print0 | sort -z | xargs -0 \
    javac -source 8 -target 8 -Xlint:-options -nowarn -g:none \
    -XDstringConcat=inline -bootclasspath "$stubs" -d "$stubs/out"
rm -rf classes
mv "$stubs/out" classes
(cd classes && find . -name '*.class' | sed 's|^\./||; s|\.class$||' | LC_ALL=C sort) |
    awk 'BEGIN { print "[" }
         { printf "    (\"%s\", include_bytes!(\"classes/%s.class\")),\n", $0, $0 }
         END { print "]" }' >classes.in
