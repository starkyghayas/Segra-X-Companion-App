#!/usr/bin/env bash
set -euo pipefail

: "${ANDROID_HOME:?Set ANDROID_HOME to the Android SDK directory}"
: "${APK_KEYSTORE:?Set APK_KEYSTORE to a signing keystore}"
: "${APK_KEY_ALIAS:?Set APK_KEY_ALIAS to the signing key alias}"
: "${APK_KEYSTORE_PASSWORD:?Set APK_KEYSTORE_PASSWORD}"

mode="$1"
version_code="${ANDROID_VERSION_CODE:-2}"
version_name="${ANDROID_VERSION_NAME:-1.0.1}"
root="$(cd "$(dirname "$0")/.." && pwd)"
build_tools="$ANDROID_HOME/build-tools/35.0.0"
out="$root/dist/segra-${mode}.apk"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
mkdir -p "$tmp/lib" "$root/dist"

add_abi() {
  local abi="$1" triple="$2"
  local source="$root/target/$triple/release/libsegra_android.so"
  if [[ ! -f "$source" ]]; then
    echo "Missing $source. Build it with: cargo build --release --target $triple" >&2
    exit 1
  fi
  mkdir -p "$tmp/lib/$abi"
  cp "$source" "$tmp/lib/$abi/libsegra_android.so"
}

case "$mode" in
  arm64) add_abi arm64-v8a aarch64-linux-android ;;
  armv7) add_abi armeabi-v7a armv7-linux-androideabi ;;
  x86_64) add_abi x86_64 x86_64-linux-android ;;
  x86) add_abi x86 i686-linux-android ;;
  universal)
    add_abi arm64-v8a aarch64-linux-android
    add_abi armeabi-v7a armv7-linux-androideabi
    add_abi x86_64 x86_64-linux-android
    add_abi x86 i686-linux-android
    ;;
  *) echo "Supported APKs: arm64, armv7, x86_64, x86, universal" >&2; exit 2 ;;
esac

"$build_tools/aapt" package -f \
  -M "$root/android/app/src/main/AndroidManifest.xml" \
  -S "$root/android/app/src/main/res" \
  -I "$ANDROID_HOME/platforms/android-35/android.jar" \
  --min-sdk-version 24 --target-sdk-version 35 \
  --version-code "$version_code" --version-name "$version_name" -F "$tmp/base.apk"
cp "$tmp/base.apk" "$tmp/unsigned.apk"
(cd "$tmp" && zip -q -r unsigned.apk lib)
"$build_tools/zipalign" -f 4 "$tmp/unsigned.apk" "$tmp/aligned.apk"
"$build_tools/apksigner" sign \
  --ks "$APK_KEYSTORE" --ks-key-alias "$APK_KEY_ALIAS" \
  --ks-pass "env:APK_KEYSTORE_PASSWORD" --key-pass "env:APK_KEYSTORE_PASSWORD" \
  --out "$out" "$tmp/aligned.apk"
"$build_tools/apksigner" verify --verbose "$out"
echo "Created $out"
