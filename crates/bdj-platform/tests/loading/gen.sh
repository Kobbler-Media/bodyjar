#!/bin/sh
exec sh "$(dirname "$0")/../compile.sh" "$(cd "$(dirname "$0")" && pwd)"
