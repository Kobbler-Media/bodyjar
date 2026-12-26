#!/bin/sh
# Rebuilds jdk/, what a real JDK prints for the Same* fixtures. Run gen.sh first; JAVA picks the JDK.
set -eu
cd "$(dirname "$0")"
mkdir -p jdk
for fixture in classes/awt/Same*.class; do
    name=$(basename "$fixture" .class)
    case $name in *\$*) continue ;; esac
    "${JAVA:-java}" -Djava.awt.headless=true -cp classes "awt.$name" >"jdk/$name.txt"
done
