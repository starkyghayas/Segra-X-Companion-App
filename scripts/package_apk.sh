#!/usr/bin/env bash
set -euo pipefail

: "${ANDROID_HOME:?Set ANDROID_HOME to the Android SDK directory}"
: "${APK_KEYSTORE:?Set APK_KEYSTORE to a signing keystore}"
: "${APK_KEY_ALIAS:?Set APK_KEY_ALIAS to the signing key alias}"
: "${APK_KEYSTORE_PASSWORD:?Set APK_KEYSTORE_PASSWORD}"

abi="$1"
case "$abi" in
  aarch64) android_abi=arm64-v8a; triple=aarch64-linux-android; file_tag=arm64 ;;
  armv7) android_abi=armeabi-v7a; triple=armv7-linux-androideabi; file_tag=armv7 ;;
  *) echo "Supported APK ABIs: aarch64, armv7" >&2; exit 2 ;;
esac

root="$(cd "$(dirname "$0")/.." && pwd)"
build_tools="$ANDROID_HOME/build-tools/35.0.0"
base="$root/target/${triple}/release/libsegra_android.so"
out="$root/dist/segra-${file_tag}.apk"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
mkdir -p "$tmp/lib/$android_abi" "$root/dist"
cp "$base" "$tmp/lib/$android_abi/libsegra_android.so"
"$build_tools/aapt" package -f \
  -M "$root/android/app/src/main/AndroidManifest.xml" \
  -S "$root/android/app/src/main/res" \
  -I "$ANDROID_HOME/platforms/android-35/android.jar" \
  --min-sdk-version 24 --target-sdk-version 35 \
  --version-code 1 --version-name 1.0.0 -F "$tmp/base.apk"
cp "$tmp/base.apk" "$tmp/unsigned.apk"
(cd "$tmp" && zip -q -r unsigned.apk lib)
"$build_tools/zipalign" -f 4 "$tmp/unsigned.apk" "$tmp/aligned.apk"
"$build_tools/apksigner" sign \
  --ks "$APK_KEYSTORE" --ks-key-alias "$APK_KEY_ALIAS" \
  --ks-pass "env:APK_KEYSTORE_PASSWORD" --key-pass "env:APK_KEYSTORE_PASSWORD" \
  --out "$out" "$tmp/aligned.apk"
"$build_tools/apksigner" verify --verbose "$out"
echo "Created $out"
