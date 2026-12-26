#!/bin/sh
# Rebuilds the classes tests/acceptance.rs runs and the output a real JDK gives for the same work.
# Needs a JDK on PATH.
set -eu
cd "$(dirname "$0")"

# The same archive as the golden test of bdj-vm.
JARBYTES=../../../bdj-vm/tests/fixtures/jarbytes/00001.jar

rm -rf classes scratch
mkdir -p classes scratch
javac --release 8 -g -d classes src/acceptance/MenuXlet.java
# Reference.java runs on the JDK only, so its class is not kept.
javac -cp classes -d scratch src/acceptance/Reference.java
java -cp "classes:scratch" Reference "$JARBYTES" > reference-output.txt
rm -rf scratch

echo "generated: $(ls classes/acceptance/*.class | wc -l) classfile(s) + reference-output.txt"