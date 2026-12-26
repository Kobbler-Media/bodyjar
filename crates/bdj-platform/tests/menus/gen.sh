#!/bin/sh
# Also packs the classes as an unsigned jar, the load seam's default status.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
sh "$here/../compile.sh" "$here"
jar --create --file "$here/jars/unsigned.jar" -C "$here/classes" menus
