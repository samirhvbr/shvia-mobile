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

## Renderer loss

The original Wry client handles Android's [renderer termination callback](https://developer.android.com/develop/ui/views/layout/webapps/managing-webview#termination-handle)
on API 26 and later. It retires the affected instance before destroying it.
The Activity, pending picker and permission results, queued page work and
Rust JNI reference stop targeting that view. The JNI check uses object
identity because the next instance can reuse the same Activity and view IDs.
One-shot evaluation callbacks are released on completion or renderer loss.

ShvIA shows a native retry screen. Retry recreates the Activity, so Wry
uses the initial local shell attributes and the shell runs its usual lock.
The app never retries a submission here. API 24 and 25 have no renderer
termination callback. A crash in the app process itself remains fatal.

Run the app unit tests after generating the Kotlin files with the Android
build. They cover disposal order, stale callbacks, late permission and
picker results, and single-use retry. To exercise the real callback, use
a disposable DEV install with a multiprocess WebView on API 29 or later.
Build and install both the DEV debug APK and the matching Android test APK.
Run `adb shell am instrument -w -e waitForActivitiesToComplete false -e class cloud.blue3.shvia.RendererExitTest cloud.blue3.shvia.dev.test/androidx.test.runner.AndroidJUnitRunner`.
This test asks Android to terminate the test app's renderer. It skips other
package IDs and verifies the native button and a new WebView after retry.
It does not verify sign-in or delivery of a message.

For an offline check, dispatch the Android workflow with the optional
`renderer` input on the branch under test. Only this run uses an accelerated
x86_64 emulator. The Gradle property `offlineRendererTest=true` adds the
debug ID suffix and removes Internet permission in the merged manifest.
The runner checks the packaged app before installation. In this mode the
instrumentation also waits for the local ShvIA document before the renderer
exits and after retry. This exercises the native integration without a
remote server or credentials. Regular builds keep their original app ID
and Internet permission.

## Updating Wry

Remove the patch and restore the registry source and checksum in the lockfile
once a compatible release includes the fixes. Check for changes to the
generated Android classes and rerun the regression tests before upgrading.
