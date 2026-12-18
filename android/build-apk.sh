#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
ANDROID_DIR="$ROOT_DIR/android"
BUILD_DIR="$ANDROID_DIR/build"
rm -rf "$BUILD_DIR"
mkdir -p "$BUILD_DIR/res_compiled" "$BUILD_DIR/classes" "$BUILD_DIR/dex" "$BUILD_DIR/apk_stage/lib/arm64-v8a"

SDK_ROOT="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-}}"
if [[ -z "$SDK_ROOT" ]]; then
  echo "ERROR: ANDROID_HOME or ANDROID_SDK_ROOT must be set."
  exit 1
fi

BUILD_TOOLS_DIR="$(ls -d "$SDK_ROOT"/build-tools/* | sort -V | tail -n 1)"
PLATFORM_DIR="$(ls -d "$SDK_ROOT"/platforms/android-* | sort -V | tail -n 1)"
ANDROID_JAR="$PLATFORM_DIR/android.jar"

NDK_DIR="${ANDROID_NDK_HOME:-${ANDROID_NDK_ROOT:-}}"
if [[ -z "$NDK_DIR" ]] && [[ -d "$SDK_ROOT/ndk" ]]; then
  NDK_DIR="$(ls -d "$SDK_ROOT"/ndk/* | sort -V | tail -n 1)"
fi
if [[ -z "$NDK_DIR" ]]; then
  echo "ERROR: Android NDK not found under $SDK_ROOT/ndk"
  exit 1
fi

HOST_OS="$(uname -s | tr '[:upper:]' '[:lower:]')"
PREBUILT_DIR="$NDK_DIR/toolchains/llvm/prebuilt/${HOST_OS}-x86_64"
LINKER="$PREBUILT_DIR/bin/aarch64-linux-android24-clang"
if [[ ! -x "$LINKER" ]]; then
  LINKER="$(ls "$PREBUILT_DIR"/bin/aarch64-linux-android*-clang | sort -V | head -n 1)"
fi

echo "==> Building Rust OpenFrond binary for aarch64-linux-android..."
cd "$ROOT_DIR"
CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$LINKER" \
  cargo build --release --no-default-features --target aarch64-linux-android

cp "$ROOT_DIR/target/aarch64-linux-android/release/openfrond" \
   "$BUILD_DIR/apk_stage/lib/arm64-v8a/libopenfrond_bin.so"
chmod +x "$BUILD_DIR/apk_stage/lib/arm64-v8a/libopenfrond_bin.so"

echo "==> Compiling Android resources with aapt2..."
"$BUILD_TOOLS_DIR/aapt2" compile \
  --dir "$ANDROID_DIR/res" \
  -o "$BUILD_DIR/res_compiled/res.zip"

"$BUILD_TOOLS_DIR/aapt2" link \
  -I "$ANDROID_JAR" \
  --manifest "$ANDROID_DIR/AndroidManifest.xml" \
  -o "$BUILD_DIR/unsigned.apk" \
  "$BUILD_DIR/res_compiled/res.zip"

echo "==> Compiling MainActivity.java..."
javac --release 11 \
  -classpath "$ANDROID_JAR" \
  -d "$BUILD_DIR/classes" \
  "$ANDROID_DIR/src/com/openfrond/studio/MainActivity.java"

echo "==> Converting bytecode to DEX with d8..."
"$BUILD_TOOLS_DIR/d8" \
  --lib "$ANDROID_JAR" \
  --min-api 24 \
  --output "$BUILD_DIR/dex" \
  $(find "$BUILD_DIR/classes" -name "*.class")

echo "==> Packaging classes.dex and libopenfrond_bin.so into APK..."
cp "$BUILD_DIR/dex/classes.dex" "$BUILD_DIR/apk_stage/classes.dex"
(cd "$BUILD_DIR/apk_stage" && zip -q -0 -r "$BUILD_DIR/unsigned.apk" classes.dex lib/)

echo "==> Aligning and signing APK..."
"$BUILD_TOOLS_DIR/zipalign" -f -p 4 "$BUILD_DIR/unsigned.apk" "$BUILD_DIR/aligned.apk"

KEYSTORE="$BUILD_DIR/openfrond-debug.keystore"
keytool -genkeypair -v \
  -keystore "$KEYSTORE" \
  -alias openfrond \
  -keyalg RSA -keysize 2048 -validity 10000 \
  -storepass android -keypass android \
  -dname "CN=OpenFrond Studio, O=OpenSource, C=US" >/dev/null 2>&1

OUT_APK="$ROOT_DIR/openfrond-android-arm64.apk"
"$BUILD_TOOLS_DIR/apksigner" sign \
  --ks "$KEYSTORE" \
  --ks-pass pass:android \
  --key-pass pass:android \
  --ks-key-alias openfrond \
  --out "$OUT_APK" \
  "$BUILD_DIR/aligned.apk"

"$BUILD_TOOLS_DIR/apksigner" verify "$OUT_APK"
echo "==> Done! Signed APK ready at: $OUT_APK ($(du -h "$OUT_APK" | cut -f1))"
