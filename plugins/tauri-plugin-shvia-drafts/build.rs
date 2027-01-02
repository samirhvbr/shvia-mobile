fn main() {
    // Only Rust calls the native plugin. Generate no webview command permissions.
    tauri_plugin::Builder::new(&[])
        .android_path("android")
        .ios_path("ios")
        .build();
}
