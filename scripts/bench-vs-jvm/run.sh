#!/bin/sh
# Compares bodyjar with a real JVM. Builds what it needs first; needs a JDK on PATH.
#
#   run.sh [startup] [--runs N]                 start-up, memory and a fixed workload
#   run.sh suite [--runs N] [--only a,b]        single operations, against java -Xint
#
# Both sides load the same class files.
set -eu
cd "$(dirname "$0")"

what=startup
case "${1:-}" in
    startup|suite) what=$1; shift ;;
esac

MENU="../../crates/bdj-platform/tests/basics"
rm -rf classes
mkdir -p classes/stubs classes/basics/basics classes/wrappers classes/bench
find java/stubs ../../crates/bdj-platform/java/src/javax/tv/xlet -name '*.java' > classes/stubs.txt
javac --release 8 -Xlint:-options -d classes/stubs @classes/stubs.txt
cp "$MENU"/classes/basics/MenuXlet.class "$MENU"/classes/basics/MenuXlet\$*.class classes/basics/basics/
javac --release 8 -Xlint:-options -cp classes/stubs:classes/basics -d classes/wrappers java/MenuStart.java java/Empty.java
javac --release 8 -Xlint:-options -d classes java/bench/BenchWork.java java/bench/Suite.java
cargo build --release --quiet --manifest-path driver/Cargo.toml

case $what in
    startup) exec python3 measure.py "$@" ;;
    suite) exec python3 suite.py "$@" ;;
esac
