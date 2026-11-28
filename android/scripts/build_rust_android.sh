#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
ANDROID_DIR="$ROOT_DIR/android"
JNI_DIR="$ANDROID_DIR/app/src/main/jniLibs"
KOTLIN_OUT="$ANDROID_DIR/app/src/main/java"

cd "$ROOT_DIR"

echo "[1/3] Building aria-uniffi for Android ABIs (arm64-v8a, armeabi-v7a, x86_64)..."
cargo ndk \
  -t arm64-v8a \
  -t armeabi-v7a \
  -t x86_64 \
  -o "$JNI_DIR" \
  build -p aria-uniffi --release

echo "[2/3] Building host aria-uniffi library for bindgen..."
cargo build -p aria-uniffi --release

HOST_LIB=""
if [[ -f "$ROOT_DIR/target/release/libaria_uniffi.so" ]]; then
  HOST_LIB="$ROOT_DIR/target/release/libaria_uniffi.so"
elif [[ -f "$ROOT_DIR/target/release/libaria_uniffi.dylib" ]]; then
  HOST_LIB="$ROOT_DIR/target/release/libaria_uniffi.dylib"
else
  echo "Error: host aria-uniffi library not found"
  exit 1
fi

echo "[3/3] Generating Kotlin UniFFI bindings..."
cargo run -p aria-uniffi --bin uniffi-bindgen -- \
  generate --library "$HOST_LIB" \
  --language kotlin \
  --out-dir "$KOTLIN_OUT"

echo "Done! Native libraries in $JNI_DIR and Kotlin bindings in $KOTLIN_OUT/uniffi"
