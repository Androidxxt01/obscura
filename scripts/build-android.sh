#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
NDK_DIR="${ANDROID_NDK_HOME:-/opt/android-sdk/ndk/29.0.14206865}"
NDK_BIN="$NDK_DIR/toolchains/llvm/prebuilt/linux-x86_64/bin"

export ANDROID_NDK_HOME="$NDK_DIR"
export ANDROID_NDK_ROOT="$NDK_DIR"
export CC_aarch64_linux_android="$NDK_BIN/aarch64-linux-android24-clang"
export CXX_aarch64_linux_android="$NDK_BIN/aarch64-linux-android24-clang++"
export AR_aarch64_linux_android="$NDK_BIN/llvm-ar"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$NDK_BIN/aarch64-linux-android24-clang"
export V8_FROM_SOURCE="${V8_FROM_SOURCE:-1}"

cd "$ROOT_DIR"
cargo build --release -p obscura-android --target aarch64-linux-android

JNI_OUT="$ROOT_DIR/android/obscura-sdk/src/main/jniLibs/arm64-v8a"
mkdir -p "$JNI_OUT"
cp "$ROOT_DIR/target/aarch64-linux-android/release/libobscura_android.so" "$JNI_OUT/libobscura_android.so"
echo "Built $JNI_OUT/libobscura_android.so"
