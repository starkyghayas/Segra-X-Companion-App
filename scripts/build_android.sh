#!/usr/bin/env bash
set -euo pipefail

: "${ANDROID_HOME:?Set ANDROID_HOME to the Android SDK directory}"
ndk_bin="${ANDROID_NDK_HOME:-$ANDROID_HOME/ndk/27.2.12479018}/toolchains/llvm/prebuilt/linux-x86_64/bin"
if [[ ! -x "$ndk_bin/llvm-ar" ]]; then
  echo "Android NDK toolchain not found at $ndk_bin" >&2
  exit 1
fi

build_target() {
  local target="$1" compiler
  case "$target" in
    aarch64-linux-android) compiler="$ndk_bin/aarch64-linux-android24-clang" ;;
    armv7-linux-androideabi) compiler="$ndk_bin/armv7a-linux-androideabi24-clang" ;;
    x86_64-linux-android) compiler="$ndk_bin/x86_64-linux-android24-clang" ;;
    i686-linux-android) compiler="$ndk_bin/i686-linux-android24-clang" ;;
    *) echo "Unsupported Android target: $target" >&2; exit 2 ;;
  esac
  echo "Building $target"
  CC="$compiler" AR="$ndk_bin/llvm-ar" cargo build --release --target "$target"
}

case "${1:-universal}" in
  arm64) build_target aarch64-linux-android ;;
  armv7) build_target armv7-linux-androideabi ;;
  x86_64) build_target x86_64-linux-android ;;
  x86) build_target i686-linux-android ;;
  universal)
    build_target aarch64-linux-android
    build_target armv7-linux-androideabi
    build_target x86_64-linux-android
    build_target i686-linux-android
    ;;
  *) echo "Supported builds: arm64, armv7, x86_64, x86, universal" >&2; exit 2 ;;
esac
