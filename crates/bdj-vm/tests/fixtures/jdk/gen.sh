#!/bin/sh
# Records in probe-results.txt what a real JDK answers. The tests of bdj-corelib compare with
# its case# and math# rows; the rest is for looking things up. Recorded with JDK 27.
set -eu
cd "$(dirname "$0")"

TMP=$(mktemp -d)
TMP8=$(mktemp -d)
trap 'rm -rf "$TMP" "$TMP8"' EXIT
javac -d "$TMP" Faults.java Throwables.java Classy.java CaseMap.java Jav.java InitCause.java Ctor.java Overflow.java \
    Wrap.java CharProbe.java MathProbe.java SysProbe.java Jav2.java Jav3.java FixProbe.java
# With Java 8 as the target, strings are joined with StringBuilder, not invokedynamic.
javac --release 8 -d "$TMP8" Jav3.java
{
    for name in Faults Throwables Classy CaseMap; do java -cp "$TMP" "$name"; done
    javap -c -p -cp "$TMP" Jav
    for name in InitCause Ctor Overflow Wrap CharProbe MathProbe SysProbe; do java -cp "$TMP" "$name"; done
    javap -c -p -cp "$TMP" Jav2
    javap -c -p -cp "$TMP8" Jav3
    java -cp "$TMP" FixProbe
} > probe-results.txt
echo "generated: probe-results.txt ($(wc -l < probe-results.txt) rows)"
