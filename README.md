# Segra TV for Android

This project is a Rust Android shell for the official Segra TV website. It
opens `https://segra.tv/` in Android's native system WebView, so the site's
responsive layout adapts to phone and tablet screens and its current content
stays up to date.

## Scope

The official site describes Segra as a Windows game recorder built on OBS.
This Android companion displays the website and links to the official Windows
release. It does not install or run the Windows recorder and does not record
Android games.

## Android project

`android/` contains an Android Studio Gradle project that packages the Rust
library as a native Android app. It targets four common Android ABIs for
universal phone and tablet support. The full screen follows orientation and
size changes, and Segra's responsive website provides its own small and large
screen layouts.

Install Android Studio with Android SDK Platform 37 and NDK installed. Rust,
Cargo, and `cargo-mobile2` are required for the native build. From this folder,
run:

```sh
cargo install cargo-mobile2 --version 0.23.0
rustup target add aarch64-linux-android armv7-linux-androideabi i686-linux-android x86_64-linux-android
cd android
./gradlew assembleUniversalRelease
```

The APK is created under `android/app/build/outputs/apk/universal/release/`.
On Windows use `gradlew.bat assembleUniversalRelease` from the `android`
folder. Set `ANDROID_HOME` and `NDK_HOME` to your installed SDK and NDK paths.

The Android Studio app shell and packaging files are checked in. This Cloud
workspace does not have the Android SDK/NDK or Android linker installed, so it
cannot produce the APK here.
