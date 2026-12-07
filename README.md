# Segra for Android

A native Android app written in Rust with `egui` and Android NativeActivity. It draws its own screens and connects to Segra's APIs directly; it does not wrap the site in a WebView. The interface uses Segra's navy and gold palette, official logo, and the site's Roboto typography.

## Features

- Search Segra games and users
- Browse game communities and covers
- Email sign-in, account registration, and sign-out
- Featured Segra clip with like, comment, watch, and download actions
- Delete your own clip by its ID
- Universal APK supports `arm64-v8a`, `armeabi-v7a`, `x86_64`, and `x86`; Cortex-A53 phones use ARM64
- Android 7.0+ (`minSdk 24`)

Like and comment require a signed-in Segra account. Registration may require email verification. Watch opens the clip page on Segra; Download opens the clip's direct MP4 URL in an Android app that handles video. Login cookies last for the current app process and are not restored after a restart.

## Build and package

Install Rust, Android SDK Platform 35, and NDK 27.2. Set `ANDROID_HOME` to the SDK directory. Build all four Android CPU targets and package the universal APK with:

```sh
scripts/build_android.sh universal
scripts/package_apk.sh universal
```

To build a single architecture, pass `arm64`, `armv7`, `x86_64`, or `x86` to both scripts. APK signing requires `APK_KEYSTORE`, `APK_KEY_ALIAS`, and `APK_KEYSTORE_PASSWORD`. Use the same keystore for future updates.
