# Draft storage on this device

The [app policy](../src-tauri/src/drafts.rs) owns opt-in, account and conversation
scope, revisions, expiration and removal. The
[bridge](../src-tauri/src/draft_bridge.rs) checks the main Chat document and
runs blocking operations off the UI thread. A single app lock serializes vault
updates. The [private plugin](../plugins/tauri-plugin-shvia-drafts/src/mobile.rs)
provides device storage to Rust. It generates no webview permissions and rejects
direct plugin invocations. Keep the plugin out of all capability files.

## What crosses each boundary

- The Rust storage API accepts a 64-digit hexadecimal account key and a complete
  JSON vault of up to 4 MiB in UTF-8. Native code validates the canonical lowercase
  key before constructing a filename. The account key identifies the vault.
  Encryption keys stay in native code. No caller can supply a directory.
- Each file contains an AES-256-GCM nonce, ciphertext and authentication tag.
  The authenticated data binds the file to its format version and account key.
  Each write uses a fresh nonce. Each platform serializes file operations.
- An absent vault returns no value. Missing keys for existing files, decryption
  failures, invalid encoding, interrupted reads and storage errors return an
  error. Preserve the editor on failure. Never write plaintext as a fallback.
  Removing an absent vault succeeds. Removal requires no decryption.
- The app's draft limits still apply inside the vault. Text is limited to
  64 KiB per draft and 32 entries per account. Entries expire 24 hours after
  the last edit. Do not store attachment bytes or filenames. The vault limit
  includes all JSON escaping and metadata.

## Unconfirmed sends

An editor and an unconfirmed send can coexist in the same authorized
conversation or new composition. A page that sees `shviaDrafts.pending === true`
can call the existing bridge with `{"op":"pending","handle":"<editor handle>"}`.
This returns the usual `handle`, `enabled`, `revision` and `draft` fields for
the pending send. No second ticket is needed. The fresh handle inherits the
original account, scope, document, HTTPS origin and five-minute deadline.

Each saved entry counts against the same 32-entry limit. Each has its own
revision and 24-hour lifetime. A pending write requires text, a UUID in
`requestId` and a positive `sentAt` timestamp. The secondary handle can only
write or remove its own revision. A stale revision fails with `conflict`.
Removing one entry preserves the other. Editing or moving the editor keeps
the pending send in its original scope. A move cannot use a pending handle
as its source or destination. Existing editor entries keep their original
storage key, including any older unconfirmed sends.

Forgetting a conversation by editor handle or ticket removes both entries
and revokes their handles. Clearing text also clears pending sends while
preserving opt-in. Disabling recovery or signing out removes the entire
account vault. None of these storage operations resends a message.

## Scope confirmation

Only a ticket is sent to the server. Native code posts a JSON object with the
single field `ticket` (64 hexadecimal digits) to
`/api/v1/mobile/drafts/redeem` on the exact origin selected by Rust.
The allowed origins are `https://ai.shvia.org`, `https://ia.shvia.org` and
`https://ia.blue3.com.br`. Requests use the platform's TLS trust, JSON headers
and an eight-second deadline. Redirects, cookies and response caching are
disabled. Only a 200 response with a UTF-8 JSON object of up to 1,024 bytes
can proceed to the app's grant validation. A failed exchange does not expose
the vault. Do not log request or response bodies, tokens, keys or draft text.

Android uses a background HTTPS connection. If a process-wide cookie handler
is installed, the exchange fails without changing that handler. iOS uses an
ephemeral URL session without cookie or credential storage. Neither transport
uses the WebView session.

## Storage by platform

**Android.** Files live under the app's `noBackupFilesDir/shvia-drafts-v1`.
The plugin uses [AtomicFile](https://developer.android.com/reference/android/util/AtomicFile)
and verifies the committed ciphertext before reporting success. AndroidKeyStore
generates the AES key. The plugin checks device lock state before reading or
writing. On Android 15 and later, newly generated keys also require an unlocked
device. Earlier releases have documented
[unlock and key-loss issues](https://developer.android.com/reference/android/security/keystore/KeyGenParameterSpec.Builder#setUnlockedDeviceRequired(boolean))
with that KeyStore option. An OS upgrade does not change the policy on an
existing key. The app's local biometric gate remains separate.

**iOS.** Files live under `Application Support/shvia-drafts-v1`. The directory
and files use complete file protection and are excluded from backups. Atomic
writes contain only CryptoKit ciphertext or the installation marker. A random
installation UUID selects a Keychain item with
[`kSecAttrAccessibleWhenUnlockedThisDeviceOnly`](https://developer.apple.com/documentation/security/ksecattraccessiblewhenunlockedthisdeviceonly).
A new container starts with a new UUID and key. An old Keychain item alone
cannot restore a vault. If a vault exists but its marker or key is absent,
the plugin refuses to create a replacement key.

## Verification

Run the app's vault and authorization tests from the repository root.

```sh
cargo test --locked --manifest-path src-tauri/Cargo.toml drafts::
```

On January 1, 2027, all 14 app tests in this group passed against an in-memory
store. Six covered pending sends, including independent revisions, shared
limits, lease expiry and removal by handle or ticket.

Check a pending send alongside an existing draft under comparison. Edit the
draft, restart the app and confirm both revisions are still available. Confirm
the server's delivery result for the saved UUID before removing the matching
pending revision. The newer text must remain intact. Repeat with a full vault,
an expired handle and a deleted conversation.

Run the standalone contract tests from the repository root.

```sh
rustc --edition 2021 --test plugins/tauri-plugin-shvia-drafts/src/lib.rs -o /tmp/shvia-draft-contract
/tmp/shvia-draft-contract
```

After Tauri has generated the Android project dependencies, run the plugin's
JVM tests from `src-tauri/gen/android`.

```sh
./gradlew :tauri-plugin-shvia-drafts:testDebugUnitTest
```

The contract tests cover canonical keys, exact origins, ticket format, UTF-8
size and inconsistent replies. The JVM tests use a temporary JCA key for
Unicode round trips, fresh nonces, wrong keys, account mismatch, corrupted
data, payload limits and bounded proof reads. These tests do not exercise
AndroidKeyStore, iOS Keychain or real HTTP exchanges.

On January 1, 2027, all three Rust contract tests and all four JVM tests
passed. The Rust plugin passed an Android ARM64 type check and Kotlin compiled
against SDK 36. A separate local harness exercised the Android command with
mock HTTPS and Tauri callbacks. All 18 cases passed, including redirects,
cookie isolation, body size and the eight-second deadline. A syntax check
covered the Swift sources and package manifest. Apple compilation, signed
devices and actual server exchanges remain separate checks.

Before release, record results on both platforms with synthetic data.

1. Opt in, edit offline under a valid grant, restart and recover only after
   authorization. Switch accounts and servers. Check an anonymous chat.
2. Interrupt an update, simulate full storage, lock the device and remove the
   test key. Check that old or new complete data remains usable where possible,
   errors are visible and the editor remains intact.
3. Check opt-out, sign-out and explicit removal. Confirm a delayed receipt
   cannot delete a newer revision. Verify reinstall, cloud restore and direct
   device transfer without importing draft text.
4. Verify the request contains only the ticket. Test a redirect, missing or
   invalid authorization, timeout and oversized response. Record outcome and
   timing without capturing secrets or text.
