# Segra for Android

Native Rust app for Segra TV using `egui` and Android NativeActivity. The app
draws its screens in Rust and talks to Segra's HTTPS API; it does not embed the
website in a WebView.

## Current features

- Search the Segra games catalog
- Search Segra users
- Email sign-in, account registration, and sign-out
- Android 7.0+ (`minSdk 24`) and ARMv7/ARM64/x86/x86_64 build targets

Segra's public API bundle exposes clip metadata editing and deletion for account
clips, but clip listing/download actions and the like/comment API routes still
need verification. Those controls are not advertised as implemented yet.
Email registration can require verification through Segra.

## Build

Install Rust, Android SDK Platform 35, NDK 27.2, Gradle 9.9.2, and the four Rust
Android targets. Set `ANDROID_HOME`, `ANDROID_SDK_ROOT`, and `NDK_HOME`.

```sh
cargo android build --release aarch64
cd android
./gradlew assembleUniversalRelease
```

The universal APK includes the ABIs built by the Gradle tasks. Use the
`universal` flavor to install one APK on 64-bit and 32-bit ARM phones and the
x86 emulator targets.
