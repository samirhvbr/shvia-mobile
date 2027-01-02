# Current architecture and features

Source review: 15 October 2026, rechecked against `master` at 0.7.14 on 5 November
2026. This describes implementation, not a store account or a build currently
installed on a phone. Changes proposed in open pull requests are not described here
until they merge.

## Runtime and ownership

[lib.rs](../src-tauri/src/lib.rs) creates one `main` WebView and opens the bundled
[startup page](../src/main.ts). It displays the Shield screen, checks reachability
and navigates to `https://ai.shvia.org`. The hosted Web owns chat, projects, files,
knowledge, model selection, account settings and responsive layout.

Login uses the WebView's same-origin session cookie. Local biometrics do not
replace server authentication or encrypt the account. No application database
or model runtime runs here. Device data still includes WebView cookies/storage/cache,
the local biometric preference, saved files, iOS export staging and APNs state.
Server/provider keys and store signing material are not shipped in the app.

## Platform matrix

| Capability | iOS | Android | Boundary |
|---|---|---|---|
| Hosted UI | WKWebView | System WebView | Hosted service, account and server configuration |
| Minimum target | iOS 15, iPhone family | API 24; compile/target SDK 36 | Source settings, not acceptance on all devices |
| Startup/reconnect | Implemented | Implemented | No offline conversation storage or AI execution |
| Biometric startup/resume gate | Implemented | Implemented | Requires plugin/device/lifecycle testing |
| Save a file | Export sheet after Documents staging | Document provider `content://` | User chooses destination; command takes no path |
| Camera/microphone | Usage strings declared | Permissions declared; hardware optional | Capture/transcription belongs to Web and needs device testing |
| Read aloud | WebView `speechSynthesis` | WebView `speechSynthesis` | Installed voices/engine vary |
| Push | APNs plugin implemented | No FCM implementation | Permission, signing and server delivery are separate |
| GitHub sign-in | Narrow in-app exception | Same rule | SSO that leaves GitHub opens externally |
| Local CLI/folder execution | Absent | Absent | Remote Code belongs to Web/Workspace |
| Custom URL scheme, Universal/App Links, incoming shares | Absent | Absent | Notification taps use a different route mechanism |

The host binary is for development/tests; it is not ShvIA Desktop and supplies
none of Desktop's local Code engines, menus or window features.

Other platform declarations in the native projects:

- iOS supports portrait and both landscape orientations (no upside-down) and
  requires `arm64` and `metal` devices ([project.yml](../src-tauri/gen/apple/project.yml)).
- The Android manifest keeps the Tauri template's Android TV entry: a
  `LEANBACK_LAUNCHER` category and the `android.software.leanback` feature marked
  not required. No TV layout or TV test exists; treat TV support as untested.
- Android debug builds allow cleartext traffic (`usesCleartextTraffic`); release
  builds do not. The ShvIA hosts are HTTPS-only either way.

## Connectivity

Startup fetches `/up` with `no-cors`, no cache and a six-second timeout. An opaque
response proves reachability, **not HTTP 200/application health**. Failure shows
reconnect controls; another automatic attempt starts five seconds after the
previous failure completes. The `online` event also retries. "Abrir mesmo assim"
bypasses this probe and still passes through the biometric gate. The splash footer
shows `v<shell version>` (from `package.json`, kept equal to `version.md`).

The remote offline banner reacts to an `offline` event (or a page that loads while
the WebView reports offline) with a same-origin `/up` probe and five-second timeout.
Unlike the startup probe, a non-2xx answer counts as a failure. While a failure is
shown, it probes every 15 seconds; `online` hides the banner, and tapping it reloads
the page. This is recovery UI, not continuous health monitoring. Reloading keeps
unsent text, not attached files or other unsent Web state.

## Biometric gate and lifecycle

The bundled origin stores `shvia_biometric` as `on`/`off`. On first available
biometric detection it offers opt-in; enabling requires authentication. Cold
start with the preference on asks to unlock. After a failed prompt, disabling
also requires authentication. Plugin options allow device-credential fallback
where supported.

The local page reports the active gate through `trava_biometrica`. On mobile
`WindowEvent::Resumed`, Rust sends a ShvIA page to the local gate, carrying only
path and query. Unlock reloads the Web page; it does not restore arbitrary DOM
state. ShvIA web brings back the text typed and not sent, not the attached files (its
`docs/FRONTEND/UNSENT-DRAFT.md`). The iOS scene manifest is part of this lifecycle contract: in scene mode,
tao 0.37.1 emits `Resumed` from `sceneWillEnterForeground` (Android: `onResume`).
That mapping is read from tao's source; it still needs device evidence on iOS 27.

On Android, [MainActivity](../src-tauri/gen/android/app/src/main/java/cloud/blue3/shvia/MainActivity.kt)
observes launches of the document, image and video pickers used by Wry and Tauri.
A matching result, including cancellation, spares one resume within ten minutes
of launch. The clock is monotonic. A resume without a result, a different request,
a new intent or Activity recreation loses the exception. Clicking a file input
alone cannot create it. Android delivers the selection to the original WebView
or dialog callback. A selection lost to expiry or recreation needs to be made again.
On iPhone both sheets stay inside the app and the next background return
still asks to unlock.

Since 0.7.17, with the lock on, a ShvIA page covers itself when the app leaves the screen
(`Suspended`), so the app switcher shows no conversation. It uncovers when the app is active
again (`Focused(true)`), or goes to the gate still covered. The page script is
[pagina.js](../src-tauri/src/pagina.js). With the lock off nothing is covered. The moment the
system takes its picture is not under the app's control: this needs device evidence.

Limits: declining the initial offer is remembered and no general settings screen
here re-enables it. Since 0.7.12, with the lock on, biometrics that are unavailable
(a Face ID lockout, biometrics removed) or a failed status query no longer let the
app through: the gate asks for the device passcode (`allowDeviceCredential`). Until
then both cases proceeded without a gate, so someone holding an unlocked phone could
fail Face ID into a lockout and open ShvIA (external review, 26/10/2026). The one
exception is a device with no passcode at all: no lock is possible there, and the
app lets the person in, by the owner's decision of 27/10/2026. The decision is
`src/trava.ts`, checked by `npm run prova:trava`. Device acceptance on iOS and
Android is still required.

## Optional recovery in Chat

Since 0.9.0, a person can enable [protected text recovery](storage.md) for this
account on this installation. It starts off. The app accepts text, a missing-file
indicator and the original delivery reference for an uncertain send. It keeps no
attachment names or bytes. The account and conversation are authorized separately
from the editor. The same Chat can review a pending approval and return to the
editor without closing its document. A phone that closes the app can recover
eligible text on the next authorized open, for up to 24 hours. The Web page
must check the original send receipt before offering to repeat a question.

## Native commands, navigation and downloads

[Capabilities](../src-tauri/capabilities/servidor-shvia.json) grant remote ShvIA
pages `salvar_arquivo` and the scoped `mobile_draft` command. The bundled origin
([default](../src-tauri/capabilities/default.json) and
[mobile](../src-tauri/capabilities/mobile.json) capabilities) gets `core:default`,
`opener:default`, `trava_biometrica` and, on iOS/Android, `biometric:default`.
No page receives direct filesystem/dialog permissions or a native
terminal/local-project bridge. `build.rs` registers the three app commands with the
ACL, and a host test fails if a remote capability grants anything else.

On the iPhone the webview opens no window, so a same-origin link with `target="_blank"`
opens in the page itself (0.7.17); until then it did nothing, «Aprovações» in the chat
included. Android's webview already does that.

Internal HTTPS hosts are exactly `ai.shvia.org`, `ia.shvia.org` and
`ia.blue3.com.br`. Ordinary external links, including `shvia.org`, open in the
system browser. GitHub HTTPS `/login`, `/login/*`, `/session` and `/sessions/*`
stay inside for OAuth. The frames the page builds from its own text (`about:srcdoc`,
`about:blank`: widgets, document previews, the Python frame) stay inside too since 0.7.16,
with nothing of the shell in them; what one of them may load is decided by the page's
`frame-src`, in ShvIA web. GitHub receives no remote capability and is excluded
from normal page-load injection. The asynchronous push path is separate, with its own URL and
host checks; see [Integration](integration.md) and its acceptance limits.

The shell adds the following to a ShvIA page when it finishes loading.

- `window.__shviaShellVersion`, the shell version. Web appends it to its top-bar
  version tag as `· app X.Y.Z` (`shviaVersionTag` in shvia-web `public/js/app.js`,
  checked at shvia-web 2.114.133), so the topbar shows both versions.
- The "Sistema Offline" banner described under [Connectivity](#connectivity).
- The cover and return handling for the biometric gate.
- The `saveFile` shim below and iOS notification status, with a token only for an opted-in account.

The bundled page's CSP limits its connections to itself, the three ShvIA hosts
and Tauri IPC. Adding a server host means changing `SERVER_HOSTS` in
[lib.rs](../src-tauri/src/lib.rs), the remote capability URLs and that CSP in
[tauri.conf.json](../src-tauri/tauri.conf.json) together
(ADR-003 in [Decisions](decisoes.md)).

The injected `window.__shviaCode` has only `saveFile({name,dataBase64})`:
`salvar_arquivo` keeps only the last path segment of the suggested name, drops
control and reserved characters (`< > : " | ? *`) and leading dots, cuts it to 120
characters and falls back to `arquivo`. It applies a nominal 50 MiB file-size guard
computed from the base64 length. Cancel returns `{saved:false,path:null}`; success
reports the suggested name rather than an Android provider URI. This is not
Desktop's `spawn`/`send` bridge.

Three refusals start with a stable code the page turns into words: `E_SAVE_SIZE`,
`E_SAVE_EXISTS` and `E_SAVE_BUSY` (0.7.17). The text after the code is for diagnosis.

iOS reserves that name in app Documents without replacing an existing file. A
collision returns an error before opening the export sheet, preserving the existing
document. Only one export may hold the native sheet at a time. Its staged file is
removed after success or cancellation, and on a write failure. A file left by an
interrupted process is treated as an existing file, not silently overwritten.
Android writes decoded bytes to the chosen provider URI. Test both paths,
cancellation and repeated names; host staging tests do not prove device acceptance.

## iOS notifications

The [Swift plugin](../plugins/tauri-plugin-shvia-push/ios/Sources/ShviaPushPlugin.swift)
adds APNs callbacks to the runtime AppDelegate, obtains a device token, presents
foreground notifications (banner, sound and badge) and passes tap routes to Rust.
The route is the notification payload's `route` key. The plugin buffers the
latest token or registration error and pending cold-start routes only until
the native channel attaches. Existing runtime APNs selectors produce an error
instead of being silently replaced. The page sees only a generic failure.

The iPhone reports `__shviaPushPlatform='ios'` and `__shviaPushStatus` through
`shvia:push-status`. The status is `off` until the signed-in page has all three
signals on this device.

- The server marks the service available with `<meta name="shvia-native-push" content="eligible">`.
- The page has a nonempty `data-chat-owner` on its body.
- Web has recorded this account's explicit choice in the origin's
  `shvia.nativePush.owner` preference. Unavailable storage counts as no consent.

The older `content="on"` marker alone cannot start a request. On the first eligible
page load after opt-in, the shell asks the OS for permission at most once per run.
After the first request, returning to the foreground or loading another
eligible page reads the current notification settings without another prompt.
The page clears its previous token while the check is `pending`. A denial
or failure clears the in-memory token and reports `denied` or `error`.
An undetermined decision reports `off`. A grant reports `granted` and
registers with APNs if the app needs a token, including after reactivation.
Rust holds the hexadecimal APNs token in process memory. The script rechecks
the origin, opt-in and account at delivery, including on token rotation.
Only an eligible page with permission receives `__shviaPushToken` and
`shvia:push-token`. Web owns cookie/CSRF registration and revocation.
Permission, receipt of a token, server registration and actual delivery each
need their own evidence.

The notice of a pending Code approval (category `SHVIA_APPROVAL`, sent by ShvIA web while its
switch is on) has one button, **Negar** (0.7.18). iOS asks for the phone to be unlocked and runs
it with the app in the background: the plugin calls `https://ai.shvia.org` with the path that
came in the notice, signed by the server for that request and that phone, which can only
refuse. No session, cookie or credential is used or kept. Any answer other than `negado`
raises a local notice that says so and opens the request. Approving is only on the page. Since 0.7.19
the plugin answers for the notices from its creation: iOS wakes a closed app with no screen, and
`load(webview:)` never runs then. Whether iOS starts the app for the button after the person closed it
from the app switcher needs device evidence.

Only `/aprovacao/<UUID>` may arrive as a notification tap. Swift buffers cold
starts until the Rust channel exists. [Rust](../src-tauri/src/approval_taps.rs)
keeps up to eight distinct waiting taps in memory for ten minutes, including
time spent in Swift. A ninth replaces the oldest. A page load or return to the
foreground offers waiting taps again. The bundled gate and external sign-in
pages cannot receive them.

The covered or relocking page defers delivery. Sign-in and account verification
also defer all taps so two notices cannot overwrite the same login redirect.
Chat calls `window.shviaOpenApproval(path)` when available, preserving the
document, attachments and typing. If the page supports
`window.shviaApprovalState(path)`, the shell checks the receipt for each tap.
Only `opened`, `discarded`, `expired` and `denied` remove the matching native item.
The page can still request sign-in or offer a manual retry after a failed read.
An older modal with only the boolean interface acknowledges the handoff itself.

After a deferral a single worker checks pending taps again after one, two and
four seconds, then every eight seconds until the queue empties or expires.
These checks poll local page state. They never retry a decision or reopen an
accepted modal in the same document. A new document can receive the outstanding
taps. On pages without the modal, the shell opens the protected route in the
same window and waits for the destination page before acknowledging it.
Returning from the back/forward cache allows the next navigation.

The APNs path itself has no account identifier. On Chat, the panel or a
standalone approval page, the first known account ID binds the tap in memory.
The page returns only `pending:<id>` for this step, with at most 19 decimal
digits. Rust accepts this reply once for that live tap and immediately checks
the page again. A different account discards the tap before the shell can
open its path. A bound tap waits on a page without an account marker, except
that an older standalone page can acknowledge its own URL. With no binding,
older pages retain same-window navigation after login.

The page also discards a tap on sign-out or if its current account conflicts
with the initial owner or recorded opt-in. A pending opt-out (`remove:<owner>`)
still identifies the same account and does not authorize token delivery.
The server checks ownership and expiry before showing a request.
Cold start, focus transitions, network loss and OAuth still need device evidence.
