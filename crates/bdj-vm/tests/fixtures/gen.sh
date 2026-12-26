#!/bin/sh
# Rebuilds the test classes and expected.txt, which holds what a real JDK answers.
# Needs a JDK whose javac still accepts --release 8.
set -eu
cd "$(dirname "$0")"

OUT=..
rm -rf classes harness
mkdir -p classes harness
javac --release 8 -g -d classes $(find src -name '*.java' ! -name Expected.java)
# The tests load Inherit without these two, as a program with missing classes.
rm 'classes/exec/Inherit$Gone.class' 'classes/exec/Inherit$Missing.class'
# Expected runs on the JDK only, so it stays out of the classes the tests load.
javac -cp classes -d harness src/exec/Expected.java

rm -f "$OUT"/*.class
for f in classes/exec/*.class classes/bench/*.class; do
    cp "$f" "$OUT"/
done

java -cp "classes:harness" exec.Expected > "$OUT/expected.txt"

echo "generated: $(ls "$OUT"/*.class | wc -l) classfiles + expected.txt"
