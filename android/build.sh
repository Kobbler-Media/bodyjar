#!/usr/bin/env bash
# Builds bodyjar for Android as one shared library behind libbluray's C API, libbodyjar.so, and lays
# it out as an AAR in a Maven repository under target/android/maven. Players link to it and depend on
# the AAR, so an app with several of them carries it once.
#
#   android/build.sh                 every ABI
#   android/build.sh arm64 arm       just those (an AAR for testing on those devices)
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
# shellcheck source=version.env
source "$ROOT/android/version.env"
ABIS=("$@")
[ ${#ABIS[@]} -gt 0 ] || ABIS=(arm64 arm x86 x86_64)
SDK="${ANDROID_HOME:-$HOME/Android/sdk}"
NDK="${ANDROID_NDK_HOME:-$SDK/ndk/$NDK_VERSION}"
BIN="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin"
[ -d "$BIN" ] || { echo "no NDK $NDK_VERSION at $NDK" >&2; exit 1; }

declare -A RUST_TARGETS=([arm64]=aarch64-linux-android [arm]=thumbv7neon-linux-androideabi [x86]=i686-linux-android [x86_64]=x86_64-linux-android)
declare -A CLANGS=([arm64]=aarch64-linux-android [arm]=armv7a-linux-androideabi [x86]=i686-linux-android [x86_64]=x86_64-linux-android)
declare -A JNI_ABIS=([arm64]=arm64-v8a [arm]=armeabi-v7a [x86]=x86 [x86_64]=x86_64)

# Panic messages name source files: none of the build machine's own paths in a published library.
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$ROOT=bodyjar --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=cargo --remap-path-prefix=$HOME=home"
export CARGO_TARGET_DIR="$ROOT/target"

OUT="$ROOT/target/android"
rm -rf "$OUT/aar"
mkdir -p "$OUT/aar"
cd "$ROOT"
for abi in "${ABIS[@]}"; do
  target="${RUST_TARGETS[$abi]}"
  linker="CARGO_TARGET_$(tr 'a-z-' 'A-Z_' <<< "$target")_LINKER"
  export "$linker=$BIN/${CLANGS[$abi]}$ANDROID_API-clang"
  cargo rustc --profile ship --locked -p bodyjar-bluray --lib --crate-type cdylib --target "$target" -- \
    -C strip=symbols -C link-arg=-Wl,-soname,libbodyjar.so -C link-arg=-Wl,-z,max-page-size=16384
  lib="$OUT/aar/jni/${JNI_ABIS[$abi]}/libbodyjar.so"
  install -D "target/$target/ship/libbluray.so" "$lib"
  "$BIN/llvm-nm" -D --defined-only "$lib" | grep -q ' T bd_open_disc$' || { echo "$abi exports no libbluray API" >&2; exit 1; }
  if strings "$lib" | grep -F "$HOME/"; then echo "$abi names paths of this machine" >&2; exit 1; fi
done

echo '<manifest xmlns:android="http://schemas.android.com/apk/res/android" package="dev.kobbler.bodyjar"/>' > "$OUT/aar/AndroidManifest.xml"
# An AAR needs its classes.jar, here one without classes.
mkdir -p "$OUT/no-classes/META-INF"
echo 'Manifest-Version: 1.0' > "$OUT/no-classes/META-INF/MANIFEST.MF"
bsdtar --format zip -cf "$OUT/aar/classes.jar" -C "$OUT/no-classes" META-INF

DIR="$OUT/maven/${GROUP//.//}/$ARTIFACT/$VERSION"
rm -rf "$DIR"
mkdir -p "$DIR"
bsdtar --format zip -cf "$DIR/$ARTIFACT-$VERSION.aar" -C "$OUT/aar" AndroidManifest.xml classes.jar jni
for t in pom.xml:"$ARTIFACT-$VERSION.pom" ivy.xml:"ivy-$VERSION.xml"; do
  sed -e "s/@GROUP@/$GROUP/" -e "s/@ARTIFACT@/$ARTIFACT/" -e "s/@VERSION@/$VERSION/" \
    "$ROOT/android/${t%%:*}.in" > "$DIR/${t#*:}"
done

echo "built $GROUP:$ARTIFACT:$VERSION ($(du -h "$DIR/$ARTIFACT-$VERSION.aar" | cut -f1)) for ${ABIS[*]}"
