#!/usr/bin/env bash
# Regenerates the golden fixtures. Needs a JDK whose javac still accepts --release 8.
set -euo pipefail
cd "$(dirname "$0")"
rm -rf out
mkdir out
javac --release 8 -parameters -g -d out src/*.java 2>&1 | grep -v 'warning\|Note' || true
cp out/*.class .
rm -rf out
echo "regenerated:"
ls *.class
