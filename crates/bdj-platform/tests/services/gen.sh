#!/bin/sh
set -eu
here=$(cd "$(dirname "$0")" && pwd)
sh "$here/../compile.sh" "$here"
jar --create --file "$here/jars/unsigned.jar" -C "$here/classes" services
