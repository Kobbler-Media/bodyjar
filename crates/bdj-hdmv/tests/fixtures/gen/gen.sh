#!/usr/bin/env bash
# Writes the fixtures again. Needs Python, a C compiler and libbluray 1.5.1 with its headers.
set -euo pipefail
cd "$(dirname "$0")"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

mkdir -p "$work/disc/BDMV"/{BDJO,CLIPINF,JAR,PLAYLIST,STREAM}
PYTHONDONTWRITEBYTECODE=1 python3 router.py "$work/disc/BDMV"
cp "$work/disc/BDMV"/*.bdmv ..
cc gt.c -o "$work/gt" -lbluray
trace() {
  BD_DEBUG_MASK=0x1000 BD_DEBUG_FILE="$work/log" "$work/gt" "$work/disc" "${@:3}"
  python3 normalize.py "$work/log" "../$1" "$2"
}
trace gt-first-play.trace "first play"
trace gt-top-menu.trace "the top menu" top
