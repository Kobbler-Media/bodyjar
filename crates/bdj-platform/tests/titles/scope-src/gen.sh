#!/bin/sh
# Compile three apps whose archives define the same class names. Needs a
# JDK on PATH; each archive compiles against its own twins only.
set -eu
cd "$(dirname "$0")"

rm -rf scratch ../scoped
mkdir -p scratch ../scoped

cargo run -q -p bdj-platform --example dump_classes -- scratch

gen_jar () {
    # $1 = the jar's source dir; $2 = the artifact name prefix.
    rm -f scratch/hj.class scratch/ai.class "scratch/$1.java" 2>/dev/null || true
    javac --release 8 -Xlint:-options -g -cp scratch -d scratch \
        "$1/hj.java" "$1/ai.java" "$1/$2.java"
    cp scratch/hj.class "scratch/$1-hj.class"
    cp scratch/ai.class "scratch/$1-ai.class"
    cp "scratch/$2.class" "scratch/$1-$2.class"
    cp "scratch/$1-hj.class" ../scoped/
    cp "scratch/$1-ai.class" ../scoped/
    cp "scratch/$1-$2.class" ../scoped/
    rm -f scratch/hj.class scratch/ai.class "scratch/$2.class"
}

gen_jar alpha AlphaXlet
gen_jar beta BetaXlet
gen_jar gamma GammaXlet

rm -rf scratch
echo "generated: $(ls ../scoped/*.class | wc -l) classfile(s)"
