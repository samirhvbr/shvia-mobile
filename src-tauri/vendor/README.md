# Android WebView compatibility

The app uses a Cargo path patch for Wry 0.57.0. Its Rust main looper and the
Kotlin client it generates belong to the same crate. The path patch makes the
same fixes available to Gradle, Tauri CLI and a clean offline Cargo build. No
build step edits a shared Cargo registry or generated Kotlin file.

The source is the published [Wry 0.57.0 crate](https://crates.io/crates/wry/0.57.0)
with SHA-256 `a819957a01b3119af85e638a38d242af76dbc87d130dca67bfd0441072e21ff0`.
It includes `src/`, `build.rs`, the normalized manifest, README, rustfmt
configuration and upstream licenses. The example targets were omitted along
with the examples. The existing URL dependency also builds on Android.
The local code changes are confined to `src/android/`. Compare that directory
to the published source when updating the dependency.

## Late Android replies

[Wry issue 1903](https://github.com/tauri-apps/wry/issues/1903) describes the
looper panic when a caller times out. Getters leave the original deadline in
place. The looper can now drop an undeliverable result. For a missing or
unparseable URL it disconnects the one-shot channel, so the caller gets an
error before Tauri tries to parse the URL. No cached origin is substituted.
The app also skips Android focus lookups while its screen lock is off.

Run `cargo test --locked --test android_reply` from `src-tauri`. It compiles
the same reply code used on Android and forces the receiver to time out
without a sleep. Also build the Android app. Host tests cannot execute JNI.

Remove the patch and restore the registry source and checksum in the lockfile
once a compatible release includes the fixes. Check for changes to the
generated Android classes and rerun the regression tests before upgrading.
