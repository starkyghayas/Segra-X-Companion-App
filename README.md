# Segra for Android

Native Rust app for Segra TV using `egui` and Android NativeActivity. The app
draws its screens in Rust and talks to Segra's HTTPS API; it does not embed the
website in a WebView.

## Current features

- Search the Segra games catalog
- Search Segra users
- Email sign-in, account registration, and sign-out
- Android 7.0+ (`minSdk 24`) on 32-bit ARM and 64-bit ARM phones

The website bundle confirms clip metadata editing and deletion routes, but the
native app currently only exposes clip deletion by ID. The inspected public
bundles did not reveal clip download, like, or comment routes, so those actions
are not implemented. Registration can require email verification. The login
cookie lasts for the current app process and is not restored after a restart.

## Build

Install Rust, Android SDK Platform 35, NDK 27.2, and the ARMv7 and ARM64 Rust
Android targets. Set `ANDROID_HOME`, `ANDROID_SDK_ROOT`, and `NDK_HOME`. Create
a signing keystore and set `APK_KEYSTORE`, `APK_KEY_ALIAS`, and
`APK_KEYSTORE_PASSWORD` before packaging.

```sh
cargo android build --release aarch64
cargo android build --release armv7
scripts/package_apk.sh aarch64
scripts/package_apk.sh armv7
```

Install `dist/segra-arm64.apk` on most current Android phones, or
`dist/segra-armv7.apk` on 32-bit ARM phones. Keep the signing keystore safe and
use the same keystore for future app updates.
