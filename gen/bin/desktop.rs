fn main() {
    #[cfg(not(target_os = "android"))]
    segra_android::main();
}
