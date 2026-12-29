#!/usr/bin/env bash
# Publishes the AAR android/build.sh laid out as the GitHub release v<VERSION> of the commit it was
# built from. Players' builds fetch the source at that tag and the library from its release.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
# shellcheck source=version.env
source "$ROOT/android/version.env"
DIR="$ROOT/target/android/maven/${GROUP//.//}/$ARTIFACT/$VERSION"
TAG="v$VERSION"

[ -f "$DIR/$ARTIFACT-$VERSION.aar" ] || { echo "nothing built for $VERSION; run android/build.sh first" >&2; exit 1; }
for abi in arm64-v8a armeabi-v7a x86 x86_64; do
  bsdtar -tf "$DIR/$ARTIFACT-$VERSION.aar" | grep -q "jni/$abi/libbodyjar.so" || { echo "no $abi in the AAR" >&2; exit 1; }
done
[ -z "$(git -C "$ROOT" status --porcelain)" ] || { echo "uncommitted changes" >&2; exit 1; }

[ -f "$ROOT/local.env" ] && source "$ROOT/local.env"
export GH_TOKEN="${GH_TOKEN:-$(gh auth token ${BODYJAR_GH_USER:+-u "$BODYJAR_GH_USER"})}"
gh release create "$TAG" -R Kobbler-Media/bodyjar --target "$(git -C "$ROOT" rev-parse HEAD)" \
  --title "$TAG" --notes "$GROUP:$ARTIFACT:$VERSION" \
  "$DIR/$ARTIFACT-$VERSION.aar" "$DIR/$ARTIFACT-$VERSION.pom" "$DIR/ivy-$VERSION.xml"
echo "released $TAG"
