#!/usr/bin/env bash
# Compiles the fixtures against the JDK's own signatures and records what
# each returns there; tests/jdk.rs holds corelib to the same answers.
set -euo pipefail
cd "$(dirname "$0")"
base=$(mktemp -d)
trap 'rm -rf "$base"' EXIT
rm -rf classes
javac --release 8 -Xlint:-options -nowarn -XDstringConcat=inline -d classes ./*.java
java -Xss16m -Dfixture.base="$base" -Duser.timezone=GMT -Dfile.encoding=UTF-8 -Duser.language=en -Duser.country=US \
    -cp classes fix.Golden Strings Lang Threads Lists Maps Dates Streams Files Net Zips Security Texts Beans BigNumbers Crypto Uris Prose Trees Reflect Locals Bundles Serial Core Readers Zones Archives Regexes Numbers Nulls Shuffles |
    sed "s|$base|/base|g" >expected.txt
rm classes/fix/Golden.class
