#!/bin/sh
# compile.sh <fixture dir>: rebuild the fixture's classes/ from its src/ against the API an
# application sees. What src-stubs/ declares (checked exceptions, mostly) comes first, then the
# platform's own classes. Needs a JDK on PATH.
set -eu
cd "$1"
scratch=$(mktemp -d "$PWD/scratch.XXXXXX")
trap 'rm -rf "$scratch"' EXIT
mkdir "$scratch/api" "$scratch/stubs"
cargo run -q -p bdj-platform --example dump_classes -- "$scratch/api"
if [ -d src-stubs ]; then
    find src-stubs -name '*.java' >"$scratch/stubs.txt"
    javac --release 8 -Xlint:-options -cp "$scratch/api" -d "$scratch/stubs" "@$scratch/stubs.txt"
fi
rm -rf classes
mkdir classes
find src -name '*.java' >"$scratch/src.txt"
javac --release 8 -Xlint:-options -g -cp "$scratch/stubs:$scratch/api" -d classes "@$scratch/src.txt"
