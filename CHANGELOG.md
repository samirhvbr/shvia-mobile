# Changelog

## 0.13.2 - Recover from an Android WebView renderer exit

- On Android 8 and later, a lost WebView renderer now leaves a native retry screen. Tapping retry opens a fresh local shell without replaying a message. Late permission and file picker results cannot reach the retired view or skip the next lock.

## 0.13.2 - Exercise WebView recovery on an offline Android emulator

- The optional Android workflow runs the renderer regression on an accelerated API 35 emulator. Its disposable debug app has a separate ID and no Internet permission. The test checks the local page before and after manual retry.

## 0.13.2 - Report recovery results before closing the last Android activity

- The isolated renderer test lets Android stop the process after JUnit reports. This prevents a normal Tauri exit during test cleanup from being recorded as a crash on slower devices.

## 0.13.1 - Handle late Android WebView replies without aborting startup

- Skip the initial focus lookup before the local shell has loaded. An Android WebView that takes longer than the caller's timeout to return a URL can now finish starting without a panic. An unavailable URL cannot authorize access to Chat.

## 0.13.0 - Refresh iPhone notification permission after returning from Settings

- After the first eligible permission request, Chat can read the current iOS choice on focus and subsequent eligible loads. Denial, errors and renewed permission replace earlier status. Reading settings does not open a system prompt.

## 0.12.0 - Identify follow-up drafts after the first send

- When a person types a follow-up while the first question awaits a receipt, a compatible Chat can move that edit to the assigned conversation after restart. Earlier comparisons stay in place.

## 0.11.0 - Keep queued questions separate and wait for confirmed deletion

- A compatible Chat can save each queued text and its delivery state under the same opt-in, scope, size and time limits as other drafts. On restart, the person reviews each question before sending it.
- A short-lived deletion handle lets Chat clear the device copy only once the server confirms deletion, even for a conversation in the sidebar.

## 0.10.0 - Keep an unconfirmed send separate from unfinished Chat text

- A compatible Chat can check the original request even if another draft is awaiting comparison or the person has typed the next question. The pending send shares the same account, conversation, opt-in and storage limits. Its expiration is independent of subsequent edits.

## 0.9.0 - Offer protected recovery of unfinished Chat text on this phone

- Recovery starts off. An opted-in account can recover its own unfinished text for up to 24 hours after a restart. Anonymous chats, attachment contents and filenames never enter the protected store.
- The signed-in page can request a short-lived scope for one conversation. The app verifies it with the same server before opening that scope. A late delivery receipt cannot erase a newer edit.
- Disabling recovery, signing out or clearing all drafts can remove saved text. A device storage or permission failure keeps the editor usable and never falls back to persistent plaintext.
- Update the host D-Bus dependency to zbus 5.19.3 for the advisory check.

## 0.8.0 - Keep Chat open during phone approvals and ask before enabling iPhone notices

- Approval taps wait for the lock and the signed-in page. A compatible Chat can review the request without losing its composer. A receipt for a tap never means a decision was made.
- An iPhone asks for notification permission only after this account opts in on this device. The Web page can distinguish permission, registration and revocation.
- Android skips the lock only for a matching picker result. A click on a file field alone cannot skip the next lock.
- Android backup and device transfer exclude private application state. The remote command list is unchanged. No persistent draft reader, signing identity or notification service is enabled by this build.

## 0.7.19 - The button and the tap of a notice work with the app closed

The app told iOS who answers for its notices when the screen was created. iOS wakes a closed app
for the button of a notice with no screen, so **Negar** had nobody to run it and did nothing, in
silence, on a phone that had been locked for a while. A tap that opened the app from closed could
be lost the same way. The plugin now answers from its creation, before iOS finishes launching the
app, which is also what Apple asks for. The end of a tap is told to iOS on the main thread.

Checked on Linux, compiling the plugin's own source with stand-ins for Apple's libraries and
waking it with no screen: 0.7.18 answers nothing, neither the button nor the tap; 0.7.19 runs the
button, says when it was not refused, and keeps the address of the tap for the page. ShvIA Bot has
the same correction in 0.3.2. **Not built for iOS and not measured on an iPhone**: item 2 of
"Pending approval" in `docs/smoke-test.md`.

## 0.7.18 - The notice of a pending approval has a button to refuse it

ShvIA web can now send the pending approvals of Code to the iPhone, off by default. The owner
chose to refuse on the notice and approve on the page. The notice has one button, **Negar**:
iOS asks for the phone to be unlocked, and the app calls the address that came with it, signed
for that request and that phone. It can only refuse, and no credential is kept in the app. If the
refusal does not go through, a second notice says so and opens the request.

Checked on Linux with stand-ins for Apple's libraries: the types of the plugin, with a planted
error as control, and the button itself against a local server (refused, already decided, expired,
403, an answer that is not JSON, no server, and an address of another site, which is not called).
**Not built for iOS and not measured on an iPhone**: the steps are in `docs/smoke-test.md`.

## 0.7.18 - A tapped notice opens its page after the lock, never past it

A tap sent the page to the notice's address right after the app, coming back, had sent it to
the lock. The last navigation wins, so the page could open without Face ID. No server notice was
being sent, so nobody met this; it would have come with the first one. On a cold start, with
the lock's own screen in front, the address was asked of that screen, which has no such page.

The address now waits until its page loads. With the app in front it opens at once; otherwise
after the lock, on the first page of a cold start, or after the sign-in. It is asked for once
after a page loads, so a session that is over leads to the sign-in and does not loop, and it is
dropped after ten minutes.

Checked: host tests of the waiting rule and `prova:pagina` (12 cases). **Not measured on an
iPhone.**

## 0.7.17 - The app covers the conversation in the app switcher, and the iPhone asks for Face ID after a file is attached

What the shell adds to a page about leaving the app and coming back is now one script
(`src-tauri/src/pagina.js`), exercised by `npm run prova:pagina`, also in CI.

- **App switcher.** With the lock on, the page covers itself when the app leaves the screen, and
  uncovers when it is active again. On the way to the lock it stays covered. Scroll position,
  focus and the text being typed stay. With the lock off nothing changes.
- **Face ID.** Opening a file picker spared the next lock for ten minutes, because on Android the
  picker is another screen and coming back from it is a return to the app. The iPhone opens it
  inside the app, so the mark was left over and the next real return could come in without Face
  ID. Only Android has the exception now, and there it also covers «save as», which locked the app
  and reloaded the page in the middle of a save.
- **«Aprovações» on the iPhone.** The webview opens no window there, and a link of ours that asks
  for one did nothing. It opens in the page.

Checked: 28 host tests, `prova:pagina` (11 cases), and the cover in Chromium and WebKitGTK over
an open dialog. **Not measured on an iPhone**: the checks are in `docs/smoke-test.md`.

## 0.7.17 - A refused save tells the page why, with a stable code

Too large, a name the app already keeps, and another save window open now start with
`E_SAVE_SIZE`, `E_SAVE_EXISTS` and `E_SAVE_BUSY`. ShvIA web turns them into words; before, it
ignored the refusal and said «Baixado». The text after the code is for diagnosis only.

## 0.7.17 - The app asks for permission to notify only while the server delivers native notices

The question came up on the first page the app opened, the sign-in included, for notices the
server does not send: collecting device tokens is off by default. iOS shows it once, so whoever
said no would not be asked again on the day the notices exist. The app now asks on a page that
carries `<meta name="shvia-native-push" content="on">`, which ShvIA web puts on the signed-in
chat page while the switch is on. With an earlier ShvIA web, or with the switch off, it does not
ask.

The iPhone-only block was type-checked on the host with the plugin call replaced. **Not built
for iOS, and not measured on an iPhone**: the check is in `docs/smoke-test.md`.

## 0.7.16 - Close six RustSec advisories in cookie, serde_json, url and zbus

CI stops on advisories published after 0.7.15; `master` stops on them too. Only
`src-tauri/Cargo.lock` changes:

| Crate | From | To | Advisories | In the phone builds |
|---|---|---|---|---|
| `cookie` | 0.18.1 | 0.18.4 | RUSTSEC-2026-0594 | yes |
| `serde_json` | 1.0.150 | 1.0.157 | RUSTSEC-2026-0649, -0650, -0659 | yes |
| `url` | 2.5.8 | 2.5.9 | RUSTSEC-2026-0592 | yes |
| `zbus` | 5.16.0 | 5.19.2 | RUSTSEC-2026-0724 | no, Linux desktop only |

`async-executor` 1.14.1, `field-offset` 0.3.8 and `pin-project-lite` 0.2.19 replace versions
withdrawn from crates.io. No ignore was added. `cargo deny check advisories`, the 27 host
tests and clippy pass. Whether the shell can be reached through any of the six was not
examined.

## 0.7.16 - Widgets and document previews of an answer open inside the app on iPhone

ShvIA draws a widget, a document preview and the frame that runs Python from text the page
already has (`srcdoc`). WebKit asks the app about each of these frames, and wry 0.57 hands
over only the address, `about:srcdoc`, without saying that it is a frame of the page. The
navigation filter did not know it, so the app refused the frame and sent `about:srcdoc` to
the system browser: the space stayed blank. `e_quadro_da_pagina` now keeps `about:srcdoc`
and `about:blank` inside. They get no shell script, no push token and no native command.

Android was not affected: Chromium's WebView does not offer `about:` navigations inside a
frame to the app (`aw_contents_client_bridge.cc`).

With the frames open, a widget could try to load an address by itself, and the app would
hand that to the system browser with no tap. ShvIA web closes that on its side, with
`frame-src 'none'` in the chat page. **Publish that web version before this app version.**

Checked in WebKitGTK 2.54, the same engine family, with the page's own frames and the
app's rule: before, the widget, the preview and the script frame were all refused; after,
all three opened, and the address a script tried to open by itself was stopped by
`frame-src`. A host test covers which addresses stay. **Not measured on an iPhone**: the
check is in `docs/smoke-test.md`.

## 0.7.15 - The Release notes of a version collect every CHANGELOG section it has, not only the first

`tools/release.sh` took a version's notes from the first heading that began with it
and stopped at the next heading of the same level, so a version delivered in blocks
showed only its newest section: the published 0.7.8 Release carries the icon note and
not the seal and CI step that shares its version, and the published 0.7.14 Release
carries the biometric-prompt note and not the push-token one. This version has several
sections too, as do 0.6.19, 0.6.24, 0.7.6, 0.7.7 and 0.7.8. The match was also by
prefix, so asking for 0.7.1 returned the section of the newest `0.7.1x` heading.
`notes_for` now keeps every contiguous section whose heading names the whole version,
each with its heading when there is more than one, and a version with one section
prints what it always printed. `docs/operations.md` says what the notes are.

Checked by running the shipped `notes_for`, old and new, over every version in this
CHANGELOG, on macOS awk, mawk 1.3.4 (20250131) and busybox awk, with identical output:
the 28 single-section versions (and one that is absent) print the same bytes; 0.6.19,
0.6.24, 0.7.6, 0.7.7, 0.7.8, 0.7.14 and this version print all their sections; 0.7.1
prints its own. Releases already published are not touched: 0.7.14 keeps the short
notes it was published with. Only this repository's copy of the script changes here.

## 0.7.15 - The resume comment in lib.rs names sceneWillEnterForeground, the callback tao 0.37.1 uses in scene mode

The comment above the mobile `Resumed` handler still said iOS's
`applicationWillEnterForeground`. The app has declared the scene manifest since 0.7.7,
and in scene mode tao 0.37.1 raises `WindowEvent::Resumed` from
`sceneWillEnterForeground`; `applicationWillEnterForeground` is its path for apps
without scenes (`platform_impl/ios/mod.rs` lists both). The handbook and the ADR note
of this version already said so, and the code comment contradicted them. A comment
only: no code, behaviour or test changed.

## 0.7.15 - A November note in the ADRs qualifies three references that no longer read as written

`docs/decisoes.md` gains a dated note under the existing implementation note:
ADR-002's `applicationWillEnterForeground` reads as `sceneWillEnterForeground`
since the 0.7.7 scene manifest (tao 0.37.1 maps it to `WindowEvent::Resumed`);
ADR-003's "item 7" of the smoke test is now its "External link" row; and the
`../../../BLUE3/BLUE3-INTRANET-MOBILE/…` links point into a private sibling
checkout and do not resolve on GitHub. The ADR texts themselves are unchanged.
Documentation only.

## 0.7.15 - The Claude Code profile README describes this repository's settings, not the desktop's

`.claude/README.md` was titled "ShvIA Desktop" and named a Python sidecar this
repository has never had. Its deny-list section listed entries `settings.json` does
not contain (`.env`, `git push --force`, `git reset --hard`, `git clean -fd`) and put
`rm -rf` and `curl|sh` under deny, although they are in `ask`. The README now
matches the file as it is and lists `launch.json` and the vendored loop-work skill.
`settings.json` is unchanged. Documentation only.

## 0.7.15 - The operations guide flags Tauri's own Android versionCode formula

`scripts/sync-version.mjs` writes `major*1_000_000 + minor*10_000 + patch*100` into
`src-tauri/gen/android/app/tauri.properties`. The Tauri CLI writes the same file
during Android builds, and its documented default (`AndroidConfig::version_code` in
tauri-utils) is `major*1_000_000 + minor*1_000 + patch`: 71100 and 7011 for 0.7.11.
Which value reaches an APK was not measured. `docs/operations.md` now says so and
says to read the code from the artifact with `aapt2 dump badging` before an upload.
No behaviour changed. Documentation only.

## 0.7.15 - The operations guide shows how to find and publish a version the Release workflow missed

The Release run for 0.7.11 on 27/10/2026 never started (zero steps; the hosted
runner refused the job), and on 05/11/2026 the newest GitHub Release is still
0.7.10, with no `0.7.11` tag. Nothing in `docs/operations.md` said how to notice
or repair that. It now says to compare `gh release list` with `version.md` on
`master`, and documents `tools/release.sh`'s dry run, current and backfill modes.

It also records what this copy of the script does with an existing Release: it
skips it, and marks `Latest` only on a Release it creates. The fleet block in
AGENTS.md says the script moves a drifted badge back; this one does not. Nothing
was published by this change. Documentation only.

## 0.7.15 - The README and the operations guide list prova:trava and prova:push with the checks CI runs

PR #13 added two npm checks to CI and left the lists of commands as they were:
`prova:trava` runs the biometric gate's decision table and then the real `biometricGate`,
`runLock` and `authOpts` against a fake native plugin, and `prova:push` evaluates the
push-token delivery function against stand-in page locations. The "Getting started" block
of `README.md` and the iOS-candidate block of `docs/operations.md` now run both after
`prova:icones`, as CI does. Documentation only.

## 0.7.15 - The development guide lists every automated check the repository runs

`docs/development.md` described `cargo test` and the npm rulers but not the rest of
what guards a change here:

- the `commit-msg` and `pre-push` hooks in `tools/git-hooks`, and the one-time
  `git config core.hooksPath tools/git-hooks` that enables them;
- `cargo deny check advisories`, which CI runs, with its local command (run on
  05/11/2026 with cargo-deny 0.20.2: `advisories ok`);
- the source checks the Rust suite already holds: the Android manifest, Android
  resource XML comments, SHA-pinned workflow actions, the `saveFile` argument
  names, and the iOS push-token script's wrapper and the filter on its callback;
- the two npm checks PR #13 added to CI, `prova:trava` and `prova:push`, in the
  command block and the CI row, with the Node.js 22.6 floor that
  `--experimental-strip-types` puts under the first;
- a table of the three workflows and their triggers. The jobs name
  `ubuntu-latest` directly, so the fleet's `CI_RUNNER` variable described in
  AGENTS.md has no effect in this repository.

The Intel-simulator line is marked unverified (`project.yml` pins
`ARCHS: [arm64]`), and `prova:bump`'s skip line for the untracked Android
`tauri.properties` is called expected. Documentation only.

## 0.7.15 - The handbook is rechecked against the 0.7.14 shell

First read against `master` at 0.7.11 (`611e1d3`) on 05/11/2026, with shvia-web
`origin/master` 2.114.133 for the Web side. PR #13 then landed as 0.7.12–0.7.14, so
the handbook was read again against `master` at 0.7.14 (`609302d`). What the code
does and the handbook did not say:

- `docs/current-state.md`: every ShvIA page load also receives
  `window.__shviaShellVersion`, which Web appends to its top-bar version as
  `· app X.Y.Z`; the bundled origin's whole permission set (`core:default`,
  `opener:default`, `trava_biometrica`, `biometric:default`); the CSP as the third
  place a new server host has to be added; the exact file-name cleaning; the offline
  banner's non-2xx rule and tap-to-reload; tao 0.37.1 emitting `Resumed` from
  `sceneWillEnterForeground`; the iOS orientations, the Android TV launcher entry
  kept from the Tauri template and the debug-only cleartext setting; APNs
  registration errors that only reach standard error.
- `docs/integration.md`, `README.md`: shvia-web and shvia-workspace are private, so
  their links open only for accounts with access; the Web behaviour this page cites
  was rechecked at 2.114.133 (source, not the deployed version).
- `docs/smoke-test.md`: a row for the two version displays the evidence record
  relies on.
- The review dates in `README.md`, `docs/README.md` and `docs/current-state.md`.

PR #13 changed the biometric gate and the push-token delivery. Its own paragraphs
(the gate's limits in `docs/current-state.md`, the push token in `docs/integration.md`,
step 3 in `docs/smoke-test.md`) were read against the 0.7.14 code: the decision table and
the passcode fallback in `src/trava.ts` and `src/main.ts`, and the two checks of the token
delivery in `src-tauri/src/lib.rs` and `src-tauri/src/push_token.js`. They agree with it.
One sentence changes: the asynchronous push path in `docs/current-state.md` now says it
has its own URL and host checks. The check lists PR #13 left out are completed in the
development guide, the README and the operations guide (separate entries of this
version). Documentation only, apart from the version carriers. `cargo test --locked`,
`npm run prova:bump`, `npm run prova:icones`, `npm run prova:trava` and
`npm run prova:push` pass.

## 0.7.14 - Exercise the actual biometric prompt during status failure

The decision table alone did not prove that the screen obeyed it. The biometric ruler now also
executes `biometricGate`, `runLock` and `authOpts` from the real TypeScript with a fake native plugin.
For both a failed status query and biometric lockout, it verifies device-credential fallback,
waiting for authentication, cancellation keeping the gate closed, and a successful retry preserving
the lock preference. `prova:trava` passes 16 cases. This does not replace device acceptance.

## 0.7.14 - Recheck the push token destination when its script executes

The native callback checks the current URL before scheduling token delivery, but navigation can
finish before the queued JavaScript runs. The delivery function now checks the HTTPS protocol and
ShvIA hostname in the page itself, on both callback and page-load delivery. Other origins receive
neither the token nor the event; a later ShvIA load still receives the stored token.

Validation: `prova:push` exercises the actual included delivery function for allowed hosts, OAuth,
lookalike hosts, HTTP, the local shell, and navigation between the native check and evaluation. Rust
tests verify that the generated script uses this function and the native host list, and rejects
invalid token strings. Installed-device acceptance remains separate.

## 0.7.13 - Deliver the asynchronous push token only to ShvIA pages

The page-load injection is limited to ShvIA hosts (`recebe_script_da_casca`), but the iOS APNs token
callback evaluated `window.__shviaPushToken = …` into whatever page was on screen, GitHub's sign-in
included, since that one arrives on its own schedule (external review, 26/10/2026). An APNs device
token alone grants nothing, but the shell's own rule (0.7.1) is that GitHub's pages get nothing. The
callback now goes through the same filter. The token stays stored, and the next ShvIA load injects it.

Tests: the source check `a_injecao_e_a_navegacao_passam_pelos_filtros` now covers the token callback.
The iOS-only code compiles only on macOS, so it was not compiled here.

## 0.7.12 - Keep the biometric lock closed when biometrics are unavailable

An external review (26/10/2026) found that, with the lock on, `biometricGate` let the app through when
`checkStatus()` threw or reported biometrics unavailable. On iOS "unavailable" includes a lockout, so
someone holding an unlocked phone could fail Face ID five times, relaunch, and open the ShvIA session
with no prompt. `docs/current-state.md` listed it as a limitation.

The gate's decision now lives in `src/trava.ts`. With the lock on, a lockout, removed biometrics or a
failed status query inside the shell all ask, and the prompt is the device passcode
(`allowDeviceCredential`, already passed). A device with no passcode at all cannot be locked, and the
app lets the person in, by the owner's decision of 27/10/2026. That covers `passcodeNotSet` in the
status, and `passcodeNotSet` / `noDeviceCredential` from the prompt.

Tests: `npm run prova:trava` (new; 14 cases of the decision, run by CI). Not verified here: the gate
needs device acceptance on iOS and Android (`docs/smoke-test.md` §Biometrics, step 3).

## 0.7.11 - Preserve existing documents when staging an iOS export

iOS export wrote to Documents/<suggested-name> before opening the save sheet and
removed that path afterward. An existing document with that name was overwritten
and then deleted even when the user cancelled the export.

Reserve the staging file with exclusive creation and refuse a collision before
opening the sheet. A guard removes only the reserved staging path after the dialog
returns or a write fails. Refuse overlapping exports: the dialog plugin has one
pending picker callback, which a second export must not replace. The suggested
name and official dialog API remain unchanged; Android is unchanged.

Host tests use real temporary files to cover existing-document preservation,
success/cancellation cleanup, repeated names, overlapping requests and recovery
after a staging error. The collision regression failed with the previous staging
behavior. Native sheet presentation, provider output and device lifecycle still
require the candidate-build checks in docs/smoke-test.md; no store upload is included.

## 0.7.10 - Close the quick-xml advisories by taking plist 1.10, and keep the zbus ones with the reason written: `cargo deny` is green again

The `Advisories` job has been red on `master` since 22/10/2026. RustSec published three
"unmaintained" notices (RUSTSEC-2026-0370/-0371/-0372) for `zvariant`, `zbus_names` and
`zvariant_derive`, which were merged into `zbus` 6. Measured 23/10/2026 with `cargo deny check
advisories`, the command the workflow runs; those three were the only errors.

- **`zbus` family: ignored, with the measurement in `deny.toml`.** The only path is
  `tauri-plugin-opener` → `zbus` 5.16, and it is compiled for desktop Linux only:
  `cargo tree -i zbus_names --target aarch64-apple-ios` and `--target aarch64-linux-android` print
  nothing, so neither shipped mobile build carries it. It shows up because cargo-deny walks every
  target. The entry says when to re-check (the opener plugin on zbus 6).
- **`quick-xml` (RUSTSEC-2026-0194/-0195, two DoS): fixed instead of ignored.** The old note said
  "cannot be fixed here, `plist 1.8.0` requires `^0.38`", and that had gone stale: `cargo update
  -p plist` takes plist 1.10.3, which accepts the patched quick-xml 0.42.0 (the desktop repository
  measured the same on its own tree). `quick-xml` ships in the binary (`tauri → plist`), so this
  closes a vulnerability that was being accepted; only `Cargo.lock` moves, two packages.
- **Fifteen stale ignores removed.** The ten GTK3 entries (RUSTSEC-2024-0411..0420, withdrawn by
  RustSec on 2026-08-14) and the five `unic-*` ones matched no crate and cargo-deny reported each
  as `advisory-not-detected`; an ignore that matches nothing reads as a decision and guards nothing.
  What remains is `proc-macro-error` (compile-time only) and the three `zbus` entries.
- `.github/workflows/ci.yml` said `deny.toml` "carries SIXTEEN exceptions" and an unfixable
  `quick-xml`; both statements were false after this change, so the comment is corrected in the
  same commit.

`cargo deny check advisories` is clean; `cargo test --locked` (21 passed) and `cargo clippy
--all-targets --locked -- -D warnings` pass locally; `npm run prova:bump` agrees on 0.7.10.
`cargo deny check licenses` still fails on the two crates of this repository themselves
("unlicensed"); the workflow runs only `check advisories`, so that is a separate change.

## 0.7.9 - The mobile handbook describes the current shell and its delivery boundaries

The README still described July's publication work and called the APNs client unbuilt,
although native push, resume lock, GitHub sign-in and file export already exist. The
handbook now covers current architecture, platform limits, development, Web/Workspace
integration and store delivery. The device checklist covers those native flows and
records evidence per build instead of treating historical checkboxes as current acceptance.

Older submission instructions, store copy, ADRs and roadmap snapshots remain available
with dated notices. Repository policy requires a documentation version bump; its carriers
are synchronized. No application logic, store account, signing credential or release is
changed by this PR.

## 0.7.8 - The app icons come from the Shield identity approved on 27/09, not the Portal

Asked "is the icon right?" at the Transporter, with the 0.7.7 IPA ready to deliver, the answer was: it was
the right file and the wrong brand. The icon inside the 0.7.7 IPA is the **Portal** (a cyan tile with ink
brackets), applied in 0.6.32 on 16/09. The brand README in SHVIA-WEB says the current identity is the
**Shield**, approved on 27/09, and the desktop (`icon.png`, 27/09) and the web favicon (01/10) already carry it.
App Store Connect shows a third face, the 0.6.5 "AI" with a wing, until a build with a newer icon is
approved. Viewed side by side, in one sheet, that was four faces for one product.

- **The cause** is an export that was never run here. SHVIA-WEB's `brand/tools/export.cjs` writes the Shield
  into the web, the desktop, this repository, the site and the Workspace; by modification times and by
  looking at each file it ran for the web and the desktop only. The site favicon is still the Portal too.
- **How it was run.** The brand doc warns the exporter writes into sibling checkouts, and its web half resolves
  its paths from the script's own location, so it ran on a **scratch copy** of the icon folders, after
  confirming the five real repositories were clean, with `sharp` and Pillow installed outside any repository.
  Diff per repository: web, 4 wallpaper files (no icon); desktop, 12 files (Windows tiles, `icon.icns`,
  `icon.ico`); site, `favicon.svg`; Workspace, 2; this repository, 73. Only this repository's 73 were brought
  over; the others were left alone.
- **What changed here:** `brand/` (`shield-app.svg`, `shield-symbol.svg`, the 1024 PNG and the mark),
  `public/brand-mark.svg` (the bootstrap, offline and lock screens use it, so the app's own screens change
  too), `src-tauri/icons/` (35 files), the 18 iOS `AppIcon.appiconset` PNGs, and the Android `mipmap-*dpi`
  PNGs (15).
- **The Android adaptive icon needed a decision the exporter does not make.** Its foreground paints the
  shield's cobalt in ink, a leftover of the Portal's dark-on-cyan foreground, and nothing touches
  `ic_launcher_background` (still `#34B3EC`). Four combinations were rendered and compared; the one kept is the
  shield in its own colours on ink `#111317`, which is the iOS composition. The foreground was rendered from
  `shield-symbol.svg` in the exporter's safe-centre transform at 108, 162, 216, 324 and 432 px, and both
  `values/ic_launcher_background.xml` and `drawable/ic_launcher_background.xml` are now `#111317`.
  `drawable-v24/ic_launcher_foreground.xml`, a Portal vector that nothing references (the adaptive icon points to
  the PNG), is removed.
- **Measured:** the 18 iOS and 18 `icons/ios` PNGs have no alpha channel; the corners are ink, and the centre
  reads cobalt on the left hemisphere and mist on the right.
- **Not done, and not claimed:** the desktop's 12 files, so the macOS dock icon of the desktop app may still be
  the previous one; the site favicon, which lives in its own repository; the 0.7.8 IPA, which comes next; and the
  App Store still shows the "AI" icon until a build with this one is approved.

## 0.7.8 - A seal and a CI step keep the app icons on one identity, and the brand doc says Shield

The icons are binary and the CI compiles no iOS, so a stale export reaches the store without anything turning
red; it did, one export behind the approved brand. This repository cannot read SHVIA-WEB (a sibling checkout the
CI does not have), so the ruler pins what it holds.

- **`brand/icones.json`** is the seal: the identity (`shield`, approved 27/09/2026), the sha256 of the source
  SVG and of 73 files (the iOS icons, `src-tauri/icons`, the Android `mipmap-*dpi`, the brand exports and
  `public/brand-mark.svg`). `npm run icones:selar` rewrites it after a deliberate export.
- **`npm run prova:icones`**, a new CI step next to `prova:bump`, fails when a file differs from the seal or is
  missing from it, when `brand/shield-app.svg` does not look like the Shield (it must carry the app-icon label,
  the ink fill and the shield path) or carries Portal cyan, when an iOS PNG has an alpha channel (colour type 4 or
  6, or a `tRNS` chunk), when the Android adaptive background is not `#111317`, when any Android XML still has
  `#34B3EC`, and when `public/brand-mark.svg` differs from the stamped symbol.
- **Four reversals, each red:** the 0.6.x iOS icon put back (1 problem: differs from the seal); the Android
  background back to cyan (3); the source SVG swapped for a Portal-coloured one (6); an iOS icon replaced by a
  transparent PNG (differs, and alpha). Restored, 73 of 73 conform.
- **`docs/brand.md`** said "Portal identity" and "cyan backgrounds". It now describes the Shield, where each
  icon lives, the seal, and the refresh procedure, including running the exporter on a scratch copy and the one
  exception: the exporter's Android adaptive foreground is a Portal leftover and has to be rendered by hand until
  the exporter is fixed upstream.
- **Limit:** the seal says "these files are what was exported", not "the Shield in SHVIA-WEB has not changed
  since". Someone who exports an old identity and then re-stamps is caught only by the source checks (label, ink
  fill, shield path, no cyan). Comparing against SHVIA-WEB belongs in that repository.

## 0.7.7 - The Tauri stack moves to 2.12.1 (tao 0.37.1), the crates and the npm packages together

The scene lifecycle that iOS 27 demands (next entry) has a second half: in scene mode the app no longer
gets `applicationWillEnterForeground`, the scene delegate does. Read in the sources: `tao` 0.35.3, the one
0.7.6 shipped, has `sceneWillEnterForeground` as an empty method and emits only `Focused` events, so the
`WindowEvent::Resumed` that 0.7.0's re-lock listens to would never fire. `tao` 0.37.1 emits `Resumed` from
that method (and `Suspended` on resign-active). The sibling project already runs this stack.

- **`Cargo.lock`:** `tauri` 2.11.5 -> 2.12.1, `tauri-runtime` and `tauri-runtime-wry` 2.12.1, `wry` 0.55.1 ->
  0.57.0, `tao` 0.35.3 -> 0.37.1, `tauri-build` and `tauri-codegen` 2.7.2. The four plugins and `swift-rs`
  1.0.8 do not move. `cargo update -p tauri` alone only reached 2.11.6, because 2.11.x pins the old
  `wry`; `--precise 2.12.1` is what moves the runtime.
- **`package.json`:** `@tauri-apps/api` ^2.12.3 and `@tauri-apps/cli` ^2.12.2. The CLI refuses to build when
  the minors differ (*"tauri (v2.12.1) : @tauri-apps/api (v2.11.1)"*, measured), so the crates and the npm
  packages move in the same commit.
- **Version carriers** go to 0.7.7 with `scripts/sync-version.mjs`.
- **Verified:** `cargo clippy --all-targets -D warnings` clean on the host with the new stack, and
  `prova:bump` green. The debug build for a device compiles and runs (next entry).
- **Not verified:** that `Resumed` really reaches the re-lock on a device. That needs the app in the
  background and back, with the Face ID lock on, and goes through TestFlight.

## 0.7.7 - The iOS app declares the scene manifest that iOS 27 demands

**TestFlight 0.7.6 did not open.** Five crash reports on the owner's iPhone 17 Pro Max (iOS 27.0.1, 24A446),
12/10 to 14/10/2026, all the same: `EXC_BREAKPOINT` / `SIGTRAP`, 0.2 s after launch, on the main thread, top
frame `___UIApplicationEvaluateRuntimeIssueForNoSceneLifecycleAdoption_block_invoke`, reached from
`-[UIApplication workspace:didCreateScene:withTransitionContext:completion:]`. An app linked against the iOS 27
SDK that has no `UIApplicationSceneManifest` is killed by UIKit the first time the system creates its scene.
The reports were already on the phone (`xcrun devicectl device copy from --domain-type systemCrashLogs`),
nobody had to wait for TestFlight's.

**Why nothing noticed.** The CI compiles no iOS, and the only simulator runtime on this Mac is 26.5, where
the same check only warns. The 0.6.5 binary in App Store Connect predates the SDK. Blue3's Flutter app is not
affected: it already declares the manifest and has a `SceneDelegate`.

- **The manifest**, with `UISceneDelegateClassName = TaoSceneDelegate` (the delegate `tao` registers) and a
  single scene, lives in the three places this repo keeps iOS keys: the `info: properties:` block of
  `gen/apple/project.yml` (XcodeGen's source), the generated `Info.plist` (what goes into the bundle) and
  `src-tauri/Info.ios.plist`. `tao` 0.37 switches its scene mode on when the key exists.
- **A ruler,** `o_ios_declara_o_manifesto_de_cenas_nas_duas_fontes`, reads the two files the build uses and
  counts a key only outside comments. Two reversals, each red: the manifest removed from the generated
  `Info.plist`, and the key kept only inside a YAML comment. Restored, 21 of 21 pass.
- **Verified on the device that crashed.** The 0.7.7 debug build, installed with `devicectl`, was still
  running at 4, 8 and 12 s after launch and later, and no crash report names 0.7.7. The two reports from
  14/10 15:22 name version 0.7.6 (the TestFlight copy that was opened first). The owner's own check: "abriu".
  The installed version was read back from the device each time: the first install had been replaced by the
  TestFlight copy and the app that "closed at once" was 0.7.6.
- **Not verified:** the Face ID re-lock after the app goes to the background and returns in scene mode
  (0.7.0's `Resumed`, see the previous entry), the exact release binary on a device (a store-signed IPA does
  not install from here; TestFlight is that test), and iPad (the target is iPhone-only). Any other Tauri iOS app
  built with the iOS 27 SDK and no manifest, Tura Notes' `ios-bringup` branch included, has the same hole.

## 0.7.7 - The Xcode 27 procedure is linked from the README, which the doc ruler demanded

`todo_doc_e_alcancavel` has been red since 0.7.6: `docs/xcode27-release-build.md` was created without a link
from `README.md`, and the tests were not run again after the document was added. The gate of that commit was
measured before the file existed. The README's list of documents now names it; 21 of 21 tests pass.

## 0.7.7 - The swift-rs workaround was not needed on Tauri 2.12.1, and the doc says so

The first release store build of 0.7.7, right after the stack moved to Tauri 2.12.1, ended in `BUILD
SUCCEEDED` with only `xcode-select` and `llvm-tools` in place: no `cargo clean` of the Swift crates, no
`llvm-objcopy` on `libTauri.a`, no fingerprint removal (the five steps 0.7.6 needed). Audit of the IPA: 3.9 MB,
0 `.a`/`libapp` in the payload, 1 `PrivacyInfo`, `UIDeviceFamily = [1]`, `MinimumOSVersion` 15.0, `DTSDKName
iphoneos27.0`, 0.7.7, `UIApplicationSceneManifest` with `TaoSceneDelegate` and the class present in the binary,
signed `Apple Distribution: BLUE3 TECNOLOGIA LTDA (S65UBCTPN5)` with `iOS Team Store Provisioning Profile:
cloud.blue3.shvia`, `aps-environment = production`, `get-task-allow = false`.

- **`docs/xcode27-release-build.md`** gets a note at the top: steps 2 to 5 are for the 2.11.x lock. The page
  stays, because a checkout still on that lock needs it.
- **Measured, not explained:** why the new stack links. `swift-rs` is still 1.0.8 and swift-rs#81 is open as
  far as this repo knows; the new `tauri` build has its own `libTauri.a`. Nobody opened it to find out.
- **Not done:** the upload. The IPA is built and audited, not delivered.

## 0.7.6 - The release build on Xcode 27 needs llvm-tools and a patched SwiftRs shim, written down until swift-rs fixes it

The 0.7.6 entry below says the probe build passes. It was a **debug** build, and the store build
is a **release** one: on Xcode 27 the two fail differently, and the first store build failed at
the link. Five attempts, each measured, and what each one taught:

- **No `llvm-objcopy`.** Cargo printed `swift-rs: llvm-objcopy not found` and the link listed
  `_init_plugin_dialog`, `_log_stdout`, `_register_plugin` … as undefined. Cause: Xcode 27's SwiftPM
  internalizes the `@_cdecl` exports of a static library, and swift-rs 1.0.8 promotes them back with
  rustup's `llvm-tools`. Fix: `rustup component add llvm-tools`.
- **Cargo's cache hid the fix.** The warning persisted after the install because the Swift build
  scripts' output is cached. `cargo clean --release --target aarch64-apple-ios` on `swift-rs` and the four
  plugin crates made them run again, and the plugin symbols resolved.
- **Three symbols still undefined:** `_retain_object`, `_release_object`, `_string_from_bytes`, all
  from `SwiftRs.o`, the runtime shim every archive embeds. swift-rs promotes only the archive member that
  carries the package's name. This is
  [swift-rs#81](https://github.com/Brendonovich/swift-rs/issues/81) (open, 15/09/2026); the proposed
  fix, #82, is open and unreleased. Promoting the four shim symbols with `llvm-objcopy` in `libTauri.a`
  (checked with `nm`: `t` → `T`, and in the archive's symbol table) was not enough by itself:
- **`rustc` bundles a static library into the rlib of the crate that links it.** `libtauri-<hash>.rlib` still
  held the old copy of `libTauri.a`. Removing only the `tauri` library unit's fingerprint made Cargo
  recompile it with the patched archive, and the build ended in `BUILD SUCCEEDED`.

**The store build, measured:** a 3.8 MB IPA (the debug probe was 18 MB). 0 `.a`/`libapp` in the payload,
1 `PrivacyInfo`, `UIDeviceFamily = [1]`, `MinimumOSVersion` 15.0, `DTSDKName iphoneos27.0`,
`CFBundleShortVersionString` and `CFBundleVersion` 0.7.6, the microphone, camera and Face ID strings and
`ITSAppUsesNonExemptEncryption = false` in the bundle. Signed `Apple Distribution: BLUE3 TECNOLOGIA LTDA
(S65UBCTPN5)` with `iOS Team Store Provisioning Profile: cloud.blue3.shvia`, valid to 2027-07-17;
entitlements `aps-environment = production` (the debug probe had `development`) and
`get-task-allow = false`. The distribution certificate is cloud-managed: the keychain still lists only
`Developer ID Application` and `Apple Development`.

- **`docs/xcode27-release-build.md`** is the procedure, step by step, with the exact commands and the
  condition to delete it (a swift-rs release that includes the fix).
- **Not claimed:** that the workaround is anything but a local patch of build intermediates, so it is
  repeated on every machine and after every `cargo clean` of those crates; that the 0.7.0–0.7.3 native code
  has run on an iPhone (it has not); the upload. The IPA is built, not delivered.

## 0.7.6 - The App Review Notes say the sign-up is open, and name the labels the screen shows

The Notes of the 09/09 resubmission said *"there is no public sign-up in the app"*. On 07/10/2026
`https://ai.shvia.org/register` answers 200, the sign-in page offers "Create one here", and the owner confirmed
the sign-up is open **on purpose**. The claim was false again: the same disagreement between what we tell
Apple and what the product does that `docs/rejeicao-20260910.md` records for the second rejection.

- **Measured, not remembered.** The form served today asks for first name, last name, email, password, the
  terms and an `age_confirmation` checkbox, all required; the three phone fields are optional; there is no
  date of birth. That is exactly what shvia-web#166 changed, so the 5.1.1(v) finding of 10/09 (phone and date
  of birth required) is answered in the product itself, not only by closing the form.
- **The labels were read from shvia-web master (2.111.108), in both languages**, because the reviewer's device
  decides which one the screen shows: Settings → System → "Account and danger zone" → card "Delete my account" →
  button "I want to delete my account" → password → "Delete permanently" (pt-BR: Sistema → "Conta e zona de
  risco" → "Excluir minha conta" → "Quero excluir minha conta" → "Excluir definitivamente"). The earlier text
  quoted only Portuguese and wrote the pane as "Conta & zona de risco", which is a comment in the Blade file,
  not the string the screen shows.
- **`docs/app-review-notes.md`** gets the text for this submission, with the sign-up paragraph and both
  languages for the deletion path. The 09/09 sections stay as the record of what was in the field then.
- **Not verified here:** the screens behind the login (no credentials in this session), that the demo account
  `apple@shvia.org` is alive and its password still matches App Store Connect, and that the deletion video is
  still attached to the version being submitted. The first two are the owner's five-minute check before Submit.

## 0.7.6 - The iOS build compiles again on Xcode 27: swift-rs moves to 1.0.8

Xcode 27.0 (27A266a) ships Swift 6.4, whose `swift build` defaults to the `swiftbuild` backend (the native
one is marked deprecated). `swift-rs` 1.0.7, which compiles every Tauri plugin's Swift package from `build.rs`,
passes `--sdk` and `-Xswiftc -sdk` the way the native backend expected, so the build of `tauri-plugin-dialog`
2.7.3 failed on the first iOS compile after the machine moved to Xcode 27: *"clang dependency scanning failure:
While building module 'AppKit'"*, with the macOS 27 SDK being scanned for an iOS target. Any Tauri 2 app with a
plugin that has iOS Swift code hits the same wall on this toolchain.

- **`swift-rs` 1.0.7 → 1.0.8**, the release whose `build.rs` says in a comment that Xcode 27's SwiftPM appends
  the host `-sdk`/`-target` after the `-Xswiftc` ones. `Cargo.lock` changes in exactly that package's version
  and checksum, nothing else.
- **Validation build:** `npm run tauri ios build -- --debug --export-method debugging` ends in
  `BUILD SUCCEEDED` and a signed 18 MB IPA, and the pre-upload audit on it is clean: 0 `.a`/`libapp` in the
  payload, 1 `PrivacyInfo`, `UIDeviceFamily = [1]`, the microphone, camera and Face ID usage strings and
  `ITSAppUsesNonExemptEncryption = false` in the bundle, built with the `iphoneos27.0` SDK. It is a probe, not
  a candidate: signed `Apple Development`, `aps-environment` still `development`.
- **The version carriers move together.** The 0.7.5 commit changed `version.md` only, so `package.json`, the
  lockfiles, `Cargo.toml`, `tauri.conf.json`, `project.yml` and the iOS `Info.plist` still said 0.7.4;
  `scripts/sync-version.mjs` propagates 0.7.6 to all of them here.
- **A trap for the next machine:** the Tauri CLI starts `xcodebuild` without the caller's environment, so
  `DEVELOPER_DIR` is ignored and `xcode-select -p` must point at `/Applications/Xcode.app/Contents/Developer`
  (`sudo xcode-select -s`) or the build stops at *"requires Xcode, but active developer directory is a command
  line tools instance"*.
- **Not done, and not claimed:** the 0.7.0–0.7.3 native code (re-lock on resume, GitHub sign-in inside the
  webview, the save-file bridge) has still not run on an iPhone; the store build and the upload are the next
  steps and are not part of this commit.

## 0.7.5 - the echo blocks are regenerated from repodocs

The marked rules in `CLAUDE.md` and `AGENTS.md` are rewritten from the single
source at [samirhvbr/repodocs](https://github.com/samirhvbr/repodocs):
`QUEUE-RULE`, `RELEASES-RULE`, `LANGUAGE-RULE`, `COMMIT-RULE` and `CICD-RULE`.
A block is replaced whole between its markers, heading included — which is what
stops a local edit from surviving a regeneration and confusing the next reader.

`QUEUE-RULE` is new and arrives here for the first time: `.continue/` holds work
that does not exist yet, and a document leaves it when — and only when — the
thing it describes **exists**. Length, language and untidiness are not exit
conditions. **Never empty that folder as tidying.**

## 0.7.4 - The Android app declares the microphone and the camera, and CI compiles it and reads them back out of the APK

OpenClaw-panel card `android` (03/10/2026). The Android manifest asked for `INTERNET` and nothing else (the biometric ones
come from the plugin), so **voice dictation and "attach a photo" did nothing on Android**: the WebView asks Android at run
time through wry's `onPermissionRequest`, and Android drops that request when the permission is not declared. Nothing noticed,
because the CI never opens the Android project.

- **`RECORD_AUDIO` and `CAMERA`** are declared in `AndroidManifest.xml`, with `android.hardware.microphone` and
  `android.hardware.camera` as `required="false"` so a device without either still installs (Play filters by `uses-feature`).
  Measured by building the debug APK before and after and reading the permissions out of each with `aapt2`: the original manifest
  gives `INTERNET` and `USE_BIOMETRIC` only; the new one adds the two, and the features show as "not required".
- **A ruler in `lib.rs`** (`o_manifesto_do_android_declara_microfone_e_camera_sem_exigi_los`) reads the manifest the build uses, as
  whole tags with the comments stripped, so a permission inside an XML comment or a `required="true"` does not satisfy it. Five
  reversals (each permission removed, the camera one commented out, a feature made required, the microphone feature removed), each red.
- **A new workflow, `android.yml`**, compiles the arm64 debug APK and then reads the permissions and features out of the APK itself
  (the file Android uses, after Gradle merges the plugins' manifests). It runs only when something that goes into the app changes
  (`src-tauri`, `src`, `plugins`, `package*.json`, the workflow), and on demand, because `ci.yml` calls compiling Android "an
  infrastructure decision of its own": it costs minutes the host-target checks do not. Built here in 43 s on a warm machine; the
  first run on GitHub is the cold measurement.
- **Not done, and not claimed:** a signed release, the AAB, x86/armv7, and running on a phone (the repo's own docs say it never
  ran on one). The signing key is the owner's and stays outside the repository. Whether the runtime prompts really appear on a device
  is the owner's check, in `docs/smoke-test.md`.

## 0.7.3 - The ShvIA page can save a file on the phone, and that is the only native command it reaches

Owner decision `mobile-download-caminho` (24/09/2026): *"minimal saveFile bridge on both
platforms, new ADR"*. Downloads did nothing on Android: wry has no download handler there, and
the page's save helper falls back to a `blob:` link, which cannot leave the page. This reopens
ADR-001 on one point, written as **ADR-005** in `docs/decisoes.md`.

- **`salvar_arquivo`**: bytes and a name in, never a path. The name is cleaned (last segment,
  no reserved characters, never empty), and anything over 50 MB is refused before decoding.
- **The system decides where.** The official `tauri-plugin-dialog` opens "save as"
  (`ACTION_CREATE_DOCUMENT` on Android, the document picker's export on iOS), and the official
  `tauri-plugin-fs` writes Android's `content://` URI. Both are called from Rust only. No
  capability grants a `dialog:` or `fs:` permission, so no page reaches either one directly.
  On iOS the plugin exports a file that already exists in Documents under that name, so the
  bytes are staged there and removed after.
- **The fence is the ACL.** `build.rs` puts the app commands under an `AppManifest`. The new
  `servidor-shvia` capability is the only one with `remote` URLs (the three `SERVER_HOSTS`)
  and grants `allow-salvar-arquivo` and nothing else. `trava_biometrica` stays local-only
  (`allow-trava-biometrica` in `default`).
- **The page calls it the way it calls the desktop:** the shell's script, which reaches the
  ShvIA hosts only, defines `window.__shviaCode.saveFile`, and `app.js` already asks
  `Ponte.tem('saveFile')`. ⚠️ **Order:** shvia-web #360 (the web starts Code mode only for a
  bridge with `spawn` and `send`) has to be in production before this build reaches users.

Tests (4 new, 19 in total): the name is only a name, the ceiling refuses before decoding, the JS
keys match the command's parameters (`dadosBase64` ↔ `dados_base64`), and a read of the
capability files the build uses: one remote capability, the `SERVER_HOSTS`, one permission, no
`dialog:`/`fs:` anywhere. Reversals, each red: grant `dialog:default`; drop a host; rename the
JS key (the first attempt edited the test's own string too and stayed green, so it was redone);
stop cutting the path from the name. `clippy -D warnings` is clean on the host and on
`aarch64-linux-android`. The debug APK builds (`tauri android build`). **Not run on a device,
and iOS does not compile here.**

## 0.7.2 - The Android build compiles again: two theme comments carried a double dash

Found while building an APK for the download bridge (panel `mobile-download-caminho`). The build
of `master` failed at `mergeDebugResources`: *"The string "--" is not permitted within
comments"*. The two `themes.xml` (day and night) have carried the comment `mesmo --bg do ShvIA
web` since 0.2.2, and XML forbids a double dash inside a comment, so aapt2 refused the whole
resource set. Nothing noticed, because CI builds no Android.

- Both comments rewritten in English, without the double dash, and saying why.
- `nenhum_comentario_xml_do_android_tem_traco_duplo` reads every XML under the Android
  resources and fails on a comment holding `--`. It also fails if it read no file at all.
  Reversal: master's `values/themes.xml` turns it red.
- `npx tauri android build --debug --apk --target aarch64` now finishes (it failed before on
  this exact error). Not run on a device.

## 0.7.1 - GitHub sign-in stays inside the app, so connecting GitHub comes back to it

Finding `f169`, the owner's answer on 24/09/2026: "it is on, fix it in the app". The web's
"connect GitHub" goes to `github.com/login/oauth/authorize` and returns to
`ai.shvia.org/integracoes/github/callback`. The app treated github.com as an external link and
opened it in the OS browser, so the callback landed where the app's session is not and the
user never came back.

- GitHub's sign-in and consent pages now load inside the webview, by path: `/login`,
  `/login/…`, `/session`, `/sessions/…` (the two-factor steps). The rest of github.com, and
  anything that only looks like it (`/login-evil`, `gist.github.com`, `github.com.evil.com`),
  still opens outside.
- The shell's script (version, offline banner, picker mark, **push token**) used to go to every
  page that was not the local shell. That was the same as "the ShvIA server" while nothing
  else loaded in the app. It is now explicitly the ShvIA server only, so GitHub's pages get
  nothing.
- A sign-in that leaves GitHub (SSO through another provider) still opens outside and does not
  return. Password and 2FA do.

Tests: `o_login_do_github_fica_no_app`, `o_resto_do_github_continua_externo`,
`so_o_servidor_recebe_o_script_da_casca` and a declared source check,
`a_injecao_e_a_navegacao_passam_pelos_filtros`. Reversals: allowing all of github.com,
injecting into every page, and dropping the rule from `on_navigation` each fail. ⚠️ The first
version of the source check read the whole file, where the assert's own string always appears,
so it passed with the guard removed. It now reads only the code above the test module.
`cargo clippy -D warnings` on the host and on `aarch64-linux-android`. Not run on a device.

## 0.7.0 - the app locks again the moment it comes back, not only at cold start

Finding `f167`, the owner's answer on 24/09/2026: "right away". Until now the Face ID/Touch ID
gate ran only at cold start. Anyone who picked up an unlocked phone with ShvIA in the
background went straight into the conversation.

- `WindowEvent::Resumed` (Android `onResume`, iOS `applicationWillEnterForeground`) sends the
  webview back to the local gate when the lock is on and the current page is the ShvIA
  server. After unlocking, the gate returns to the same page.
- Only the page's path and query travel (`?relock=/chat/42`), never a host, on both sides:
  Rust builds it from the current URL, and the shell accepts only `/…` that is not `//…`.
- The preference lives in the local shell's `localStorage`, which the native side cannot
  read, so the shell reports it through a new app command, `trava_biometrica`, on every start
  and after every change. The remote page still has no IPC.
- A file picker opened in the last 10 minutes spares one resume. Android runs the picker as
  another activity, so coming back from it is itself a resume, and relocking there would
  reload the page and lose the chosen file.

Tests: `a_retrava_volta_so_pelo_caminho`, `so_a_pagina_do_servidor_retrava` and
`o_js_da_retrava_poupa_o_seletor_e_leva_o_alvo_como_texto`. Reversals: accepting `http`, carrying
the host, and not spending the picker mark each fail exactly one of them. Checked with
`cargo clippy -D warnings` on the host and on `aarch64-linux-android`, because CI compiles only
the host and the `Resumed` branch exists only on mobile. Not run on a device: Face ID needs a Mac
and an iPhone.

## 0.6.37 - the permission lists follow repodocs: five commands move to ask, seven rules leave deny

`rm -rf` and `curl`/`wget` piped into a shell leave `deny` and now ask for confirmation.
Reading `.env`/`.env.*`, `git push --force`/`-f`, `git reset --hard` and `git clean -fd`
leave `deny`. Key reads (`*.pem`, `*.key`, `*.p8`, `*.p12`, `*.pfx`) stay blocked. The
owner's decision on 24/09/2026, replicated from repodocs 1.17.0 (ADR-028).

## 0.6.36 - the missing TLS pinning becomes a written decision

ADR-004 in `docs/decisoes.md`: no certificate pinning, and why. The absence was measured
in the 21/09 sweep (finding `f172`) and nothing in the repository said whether it was a gap
or a choice. The cost of pinning here is concrete: the server's Let's Encrypt certificate
renews every 90 days, and a broken pin can only be fixed by a build that waits for Apple's
review. The ADR also names what would reopen the question.

Documentation only.

## 0.6.35 - the repository stops choosing the model

`CLAUDE_CODE_SUBAGENT_MODEL` leaves `.claude/settings.json`. The model is now the user's
choice, made with `/model`, and a subagent inherits it: by default Claude Code gives a
subagent the session's model, and this variable was the only thing making it different —
with the session on Opus 5.5, subagents were measured on Opus 5, because the variable names
the `opus` alias and the alias still resolves through the organization's managed pin.

`.claude/README.md` stop(s) describing a model profile.

Rule and measurement: repodocs ADR-027.

No test: configuration and documents. Checked that the file parses and that repodocs
runbook §7's check is silent here.

## 0.6.34 - the model pin leaves .claude/settings.json

`"model": "opus[1m]"` and the `ANTHROPIC_DEFAULT_OPUS_MODEL` env pin are gone.
The window suffix was a version pin in disguise — the 1M variant existed only for the
previous Opus, so every session was born on it while the catalog already offered the
newer one. The env var is worse than a pin: it redefines what `opus` means for
everything that reads it, the model picker included.

It unblocks nothing on its own: the deciding layer is the account's server-managed
settings, which outrank every local file. Rule, measurement and what to write instead
(`"model": "opus55"`, the version named): repodocs ADR-026.

No test: two JSON keys and a comment. Checked that the file still parses.

## 0.6.33 - the second rejection, verbatim, and the rule that paid for itself on first use

`docs/rejeicao-20260910.md` holds the App Review message of 10/09 word for word. The rule
to do this was written in 0.6.30, one rejection ago, after the paraphrase of the *first*
message had hardened into fact across four files. It paid immediately.

**What the literal text settles before anything else: the two findings of 12/08 are
gone.** Neither the dead microphone nor the unreachable account deletion is mentioned.
They passed. The only new finding is 5.1.1(v) again, but a different clause — sign-up
required a **phone number** and a **date of birth**, and neither is needed for the app to
work.

**The cause Apple did not name, and it is the one worth remembering.** The reviewer
reached a **public sign-up form** — while the App Review Notes of that same submission
said *"there is no public sign-up in the app"*. The claim was false, and it is what put
the reviewer on that screen. `config/security.php` in SHVIA-WEB argues at length that the
default for `REGISTRATION_OPEN` is closed *"so that the insecure state requires an
explicit and traceable act"*, that closing removes no onboarding because admins create
accounts through the API, and that anonymous sign-up was the premise of the c188 pentest
findings. Production had it open.

**Third submission in a row where the app and what we told Apple disagreed** — first the
microphone, declared hidden while it worked; now sign-up, declared absent while it was
open. Both statements were true when written. Neither was re-checked. That is the same
sentence this repository has now written four times in eight days.

**Fixed in production with no code**, because the plumbing was already right: the login
screen hid the link behind `config('security.registration.open')` and the route was
already gated on GET and POST, so `REGISTRATION_OPEN=false` plus `config:cache` removed
the form. Verified from outside: `GET /register` **403**, no sign-up link on the login
page, `/up` 200. The code change for the day sign-up reopens is
[shvia-web#166](https://github.com/samirhvbr/shvia-web/pull/166).


## 0.6.32 - adopt the Portal product identity

Replace the previous ShvIA mark with the approved Portal symbol. Refresh application icons and browser/splash assets from the canonical artwork in SHVIA-WEB `brand/atual`; the previous files are archived in `brand/versao1`. See `docs/brand.md` for scope and regeneration.

Entries follow the commit-message format (`version - comment`), newest first — the same
convention as the sibling repositories. This file did not exist until 0.6.16; earlier
history lives in the git log.

## 0.6.31 - resubmitted: 0.6.5 is back in review, and the checklist says so

Submission `e0dccd27-4003-48e8-ac7e-f4ec6ca16e31` — the same thread as the 12/08
rejection — went back to *Waiting for Review* on 09/09/2026 at 13:36, with the same
build **0.6.5**, no new binary, automatic release. §3 of the checklist now records
what was actually done instead of six open boxes.

What the day changed in the submission: the account-deletion path entered the Notes,
where it had never been, on the guideline that caused the rejection; the claim that the
microphone was hidden came out, because it records and transcribes again; the video was
recorded with a throwaway account and re-encoded from 61 MB to 3.0 MB at the same
1320×2868; Face ID was exercised on hardware for the first time.

No Resolution Center reply, and that is correct: after resubmission the thread is
read-only, and Apple's own message names the Notes field as the place *"for future
submissions"* — which this is.

**The method lesson, and it repeated four times in one day: a correct measurement that
nobody re-ran after the thing it measured changed.** Push declared absent for 36 days
after it shipped. The microphone declared hidden after it came back. The four
`Info.plist` keys deleted by a commit about iPads and unmeasured for 26 days. And *"Apple
does not require the video"*, written without opening a message that was one click away.
None was carelessness at the moment of measuring; all four were the absence of a second
measurement. **A checkbox has no expiry date; a measurement does.**

Three items carried forward, all recorded with why they are not blockers: the exact
version of the cable-installed build that exercised Face ID, the leftover iPad
screenshots, and `stt.enabled` reflecting a variable rather than the transcription
service's health.

## 0.6.30 - the literal rejection is finally in the repository, and it refutes our own correction of it

`docs/rejeicao-20260812.md` holds the message from App Review verbatim — Submission ID,
review device, both guidelines, the Next Steps. This obeys the rule written on 29/08
(*"paste the literal Resolution Center message into `docs/` on the NEXT rejection"*),
and it did not take a next rejection: the original was in App Store Connect the whole
time, and it took opening the thread to reply to it.

**It refutes 0.6.13.** That entry declared *"'Apple requires the video' is OUR claim,
not a quote from them (…) a video is cheap reinforcement, not a proven requirement"*.
The message asks for it in as many words: *"reply to this message with a screen
recording captured on a physical device that demonstrates"* — and lists the three
things it must show, all of which the recording of 09/09 does. It also says the Notes
field is **additional**: *"Include the recording in the Notes field (…) for future
submissions"*. So the video goes on the **reply** and in the Notes, not one or the
other.

**The mechanism is worth more than the fact.** 0.6.13 was right that the claim had
hardened from paraphrase into fact across four files with no source. It then corrected
that paraphrase **with another paraphrase**, written by someone who also had not read
the message — and it wrote the very rule that would have caught it, filing it for the
*next* rejection while the original of *this* one was one click away. **A wrong claim
and its correction can share the same defect**, and the second one feels more rigorous
precisely because it is tearing something down.

Two more things the literal text settles: the review ran on an **iPad Air 11-inch** on
a binary already at `TARGETED_DEVICE_FAMILY: "1"`, so iPhone-only does not keep the app
off a tablet in review and the leftover iPad screenshots were never the invitation; and
the 2.1(a) complaint is literally *"no action or further response was produced after we
tapped on Microphone option"*, which the microphone working since 09/09 answers as
written.

## 0.6.29 - the letter to Apple said the microphone was hidden, and it is visible and working

Found on 09/09/2026, hours before the resubmission, and it would have been contradicted
by the reviewer's first screen — on **the same guideline that already rejected the app**.

The 12/08 fix (web 2.100.2) did hide the button: inside WKWebView
`webkitSpeechRecognition` exists and does not work, so a visible control did nothing.
What nobody went back to look at is the **Plan B two lines below it** in `app.js:7654` —
`else if (canRecord && window.SHVIA_STT_ENABLED)` — which brings the button back when
server-side transcription is on. And it was turned on afterwards:
`config("stt.enabled")` answers `true` in production, through the
`(bool) env('STT_HOST')` fallback with `STT_HOST=http://127.0.0.1:8000`.

**Samir's device test on 29/08 — *"the microphone disappeared from the composer"* — was
true that day and aged.** Same shape as §2.1 of the checklist, which declared the push
client absent for 36 days after it shipped: the measurement was right, and nobody re-ran
it after the thing it measured changed. Two of these in one repository in one week is
not bad luck; it is what a checkbox does when it outlives its measurement.

**Measured on the iPhone on 09/09:** the icon is in the composer and the box shows
*"Transcrevendo…"*. So the prepared Resolution Center answer and the App Review Notes
were both rewritten — and the true version is the stronger one: *"the button works"*
beats *"we hid the button"*.

**The risk that comes with it, and the measurement that closes it.** `stt.enabled` is
`(bool) env('STT_HOST')`: the button appears because a variable exists, not because the
service is healthy. Whisper runs as the Docker container `whisper` — `/health` returns
**200** and its restart policy is **`unless-stopped`**, so it survives a reboot, which
was the question worth asking for a review window that can land on a weekend. What
stays true is that a deliberate stop is not reverted and nothing on the client notices;
making `stt.enabled` reflect health rather than presence is a queue item, not a blocker.

## 0.6.28 - Face ID was exercised on the device, closing the submission's declared number-one risk

**Samir, 09/09/2026:** the build installed over the cable on his iPhone opens with
Face ID. Smoke-test item 10 had been open since July and was the risk this repository
named first: without `NSFaceIDUsageDescription` iOS **terminates the process** on the
first `evaluatePolicy` call — which in this app is the "Ativar Face ID" card of the
first run, the first screen an Apple reviewer sees — and no build on real hardware had
ever taken that path, because the 0.3.13 that went to TestFlight predates the 0.4.0
that added biometrics.

It holds for the binary under review: the key is in the `Info.plist` of **0.6.5**
(`git show 3c68779:` shows all four), which already excluded the defect by
construction; what was missing was the hardware test, and it exists now. The App Store
Connect Notes promise this feature to Apple, so the claim now has a test behind it and
not only code.

⚠️ Recorded with its gap: *"the build I installed over the cable"* is not a version
number. Any build ≥ 0.4.0 proves the path does not kill the app, which is what the item
needed — but this file has just spent 36 days on a correct measurement nobody re-ran
(§2.1, push), so the exact version goes in on the next pass.

## 0.6.27 - the character counter on the Notes field counts DOWN, and reading it as "used" invented a problem

The 0.6.26 review recorded the Notes as *"3,387 characters, excerpt as read"* and
raised an alarm: only 18% of the field had been seen, 2,774 characters were unread,
and nothing should be pasted over them.

**All of it was one misread number.** The counter under that field shows what is LEFT
of 4,000, not what is used. The text was **613** characters — the whole of it — and
3,387 was the room remaining. The finding it seemed to undermine (account deletion is
absent from the Notes) was right all along.

**What settled it was writing, not re-reading:** pasting a block of `aaaa…` moved the
counter from `3,389` down to `2,659`. Adding characters lowered the number. Five
seconds, and no amount of staring at the screen decides it, because the number carries
no unit next to it. The replacement text later measured 1,408 characters and the field
stopped at `2,592`, which closes the arithmetic from the other end.

The alarm failed in the safe direction — the unsafe one was overwriting 2,774
characters nobody had read — but the cheap test existed the whole time and was not run.
Recorded next to the text it is about, because the next person to read that field will
see the same unlabelled number.

## 0.6.26 - the App Store Notes lived only in a browser form, and two of their claims were wrong

The **Notes** field of App Store Connect — the first thing a returning reviewer reads —
held 3,387 characters that existed nowhere in this repository. `docs/testflight-checklist.md`
§3 carried a *proposed* text that was never the one in the field. Two versions of the same
paragraph, one in a form and one in a repo, is how a claim drifts away from the product
without anybody deciding it should. The literal text now lives in
`docs/app-review-notes.md`, with its review.

**What the review found, ordered by cost:**

🔴 **Account deletion is not mentioned at all** — and that is the guideline the app was
rejected under on 12/08 (5.1.1(v)). Everything else on that screen is optional next to it.

🔴 **"voice dictation" contradicts the fix and the Resolution Center answer.** Measured:
the `iOSWebView` / `webSpeechUsavel` guard is at `public/js/app.js:7648-7651` in SHVIA-WEB
and production serves the same md5 as the local master, so the microphone control **is
hidden** inside the WebView — that was the fix for 2.1(a). The Notes promise a feature the
app deliberately no longer offers, while the Resolution Center reply in the same submission
says the opposite. A reviewer who goes looking does not find it, on the exact guideline that
already failed once.

🟡 **The push promise has an unverified last mile.** *"a test notification can be triggered
for the demo account on request"* is an offer someone can hold us to inside a review window.
The client half is real; what is not verified from here is the Push capability on the App ID,
`APNS_*` in production, and `aps-environment=production` in the uploaded IPA.

A proposed replacement text is in the new file.

**And the review forced a correction here.** §2.1 of the checklist claimed the push client
did not exist — an unchecked "(a) shell Tauri" and a dated note reading *"Reconferido em
30/07 (SHVIA-WEB 2.88.8): `grep __shviaPushToken` não acha nada"*. True on 30/07, false
since **0.6.0** (04/08), which shipped the complete client: `tauri-plugin-shvia-push` in
`lib.rs`, and three occurrences of `__shviaPushToken` in SHVIA-WEB's `app.js`. **The
measurement was right and was never re-run after the thing it measured changed** — 36 days
of a document asserting the absence of code that was in the build under review. Found only
because the Notes promised push to Apple.

## 0.6.25 - the new MacBook signs, and the certificate it first issued was not Samir's

`~/x/migrando_notebook.md` §6, open since 04/09, is closed: this machine now builds and
signs for iOS. Rust iOS targets and XcodeGen 2.46 installed, Apple ID signed into Xcode,
and `Apple Development: Samir Hanna Verza (38XVCT76PZ)` issued under `OU=S65UBCTPN5`,
valid to 09/09/2027.

**The trap worth writing down.** The first `Manage Certificates ▸ + ▸ Apple Development`
issued `Apple Development: Tiago Razera (K3SM2U9F48)`: Xcode issues under **whichever
Apple ID is signed in**, and the account inherited on this Mac was a colleague's. The
team came out right, so it signed and nothing complained — only the `CN` gave it away,
and the Xcode list showed the name *"Samir's MacBook Pro"* for it. **The "Name" column
lies; the `CN` does not.** Builds would have carried someone else's identity and would
break the day his membership changed. Revoked and deleted the same day; `samirhv@me.com`
turned out to already hold a seat in the team, so no invite was needed.

**Validation build, which is also the end-to-end proof of 0.6.24.** `tauri ios build
--debug --export-method debugging` produced a signed 16 MB IPA, and the §0 pre-upload
audit on it is clean: 0 `.a`/`libapp` in the payload, 1 `PrivacyInfo`, `UIDeviceFamily =
[1]`, and **all four usage keys present in the bundle** — the keys restored in 0.6.24
reach the binary, not just the tree. Signed `cloud.blue3.shvia`, `TeamIdentifier
S65UBCTPN5`.

Nothing here changes the pending resubmission, which reuses the 0.6.5 already in App
Store Connect. This IPA is a probe, not a candidate — do not upload it.

## 0.6.24 - the four iOS usage keys were deleted by the iPad rollback, and nothing measured it

Found on 09/09/2026 while setting up the new MacBook for the iOS build.

**Commit 0.6.8 (14/08), removing the `~ipad` orientations to go back to iPhone-only,
deleted the whole tail of `gen/apple/shvia-mobile_iOS/Info.plist`** — the four usage and
compliance keys went out with the orientations, in a diff that reads as being about
iPads. `NSMicrophoneUsageDescription`, `NSCameraUsageDescription`,
`NSFaceIDUsageDescription` and `ITSAppUsesNonExemptEncryption` have been absent from the
file the Xcode target bundles for 26 days.

**The submission is not affected.** 0.6.5, the binary in review at App Store Connect, is
*older* than the regression and carries all four (`git show 3c68779:` — verified). What
was at risk was the next build out of this tree, and specifically the risk this
repository had already named as number one: without `NSFaceIDUsageDescription` iOS
**terminates the process** on the first `evaluatePolicy` call, which in this app is the
"Ativar Face ID" button of the first run — the first screen an Apple reviewer sees. The
same build would also have lost mic and camera in the WebView, and would have brought
back the export-compliance question on every upload.

**Why it survived 26 days:** `docs/testflight-checklist.md` §1.2 said `[x]` for all
three, no build came out of the tree in between, and the checklist was the only thing
anybody consulted. A checkbox is not a measurement.

**Root cure, not a patch.** The four keys now live in the `info: properties:` block of
`gen/apple/project.yml` — which is what XcodeGen *generates* the plist from, so they
survive `xcodegen generate` and `tauri ios init` — **and** in the generated plist, which
is what the target actually bundles. This is the lesson `.entitlements` taught on 04/08,
when a hand edit to a generated file silently dropped `aps-environment`: for a generated
file, the source of truth is the generator's input. `src-tauri/Info.ios.plist` still
carries the four on purpose, but it is explicitly *not* accepted as proof — 31/07 proved
`tauri ios init` does not merge it.

**New ruler `as_quatro_chaves_do_ios_estao_nas_duas_fontes`**, which fails `cargo test`
if either copy loses any of the four. It checks both files rather than one because keys
in the yml alone are absent until somebody regenerates, and keys in the plist alone die
at the next init.

The checklist's §1.2 now carries the correction instead of the three false `[x]`, and
§1.1 records what the new MacBook can and cannot do: it compiles for iOS (Rust targets
and XcodeGen installed today) but has **no Apple ID in Xcode and no iOS certificate**, so
it cannot yet sign. That blocks no part of the pending resubmission, which reuses 0.6.5.

**Measured.** 7/7 green, clippy clean. Reversion: `plutil -remove
NSFaceIDUsageDescription` on the generated plist → red, naming the key and the file.

## 0.6.24 - the release workflow was the one action left unpinned, and it made the ruler red

`toda_action_do_ci_esta_pinada_por_sha`, added in 0.6.19, has been **failing in master
since the day it was written**: `release.yml:44` carried `actions/checkout@v5`, a moving
tag. The ruler was authored in the same delivery as `release.yml`'s sibling workflow and
never run against the tree it landed in.

Pinned to `fbc6f3992d24b796d5a048ff273f7fcc4a7b6c09 # v5`, the format `ci.yml` already
uses. This is the whole point of the ruler: a tag is a pointer its owner can move, and
`release.yml` runs with `contents: write`.

**Measured.** 7/7 green — the suite could not go green before this.

## 0.6.23 - the git hooks arrive from repodocs and are enabled here

Both hooks of the standard now run here: `commit-msg`, which checks the shape of
the subject (`X.Y.Z - description`), refuses a Conventional Commits prefix and a
vague message, **and checks that the subject's `X.Y.Z` is the version this commit
carries in `version.md`**; and `pre-push`, which compares the local `version.md`
against the remote default branch for a repeated version and for one that moves
backwards.

The hook does **not** check the language and could not: what it measures is the
shape and the number.

Until now the commit rule lived here only as prose in `CLAUDE.md`, and prose is
what gets forgotten at the end of a long session. On 07/09/2026 the hooks were
enabled in 3 clones out of 58, and two repositories of the fleet were measurably
off the norm with nothing to say so.

Escape hatch, declared in both: `REPODOCS_NO_HOOK=1`. It exists so the hooks stay installed —
a guard with no declared bypass gets bypassed with `--no-verify`, which switches
off every guard at once. In a fresh clone, enable them with
`git config core.hooksPath tools/git-hooks`.

## 0.6.20 - COMMIT-RULE replaces the COMMITTER delegation: the agent commits again

The `PS — Commits: a skill COMMITTER cuida disso` block in this repository's
agent instructions said that committing and pushing were not the agent's job,
because a cron cycle would package the commit from the changelog entry. That
skill was switched off across the fleet on 03/09/2026 — `.committer.yml` here is
`enabled: false` and nothing reads it any more. Switching off the automation did
not unwrite the delegation, so the instruction stayed behind pointing at a cycle
that no longer runs: an agent reading it stops at a dirty working tree that
nothing is watching.

Replaced by the `COMMIT-RULE` echo block, whose single source is
[samirhvbr/repodocs `docs/versioning.md`](https://github.com/samirhvbr/repodocs/blob/master/docs/versioning.md#who-commits-and-when)
(ADR-016 there). It says the opposite and says it in one place for the whole
fleet: the agent commits, nothing is reported as finished until it is committed,
one subject per commit, and a large delivery is split into blocks grouped by
subject. Being a delimited block rather than per-repo prose is the point — the
COMMITTER rollout put bespoke wording into 42 files and left no mechanical way
to find and replace it when the decision behind it was reversed.


## 0.6.19 - clippy was red where CI never looked, and four guards become tests

`mod tests` sat in the middle of `src-tauri/src/lib.rs` with `run()` declared below it.
`clippy::items_after_test_module` rejects any item declared after the test module, so
`cargo clippy -- -D warnings` was **already failing in this repository before
02/09/2026** and nobody saw it, because CI here did not run clippy. Same family as
finding **F-20**, which had measured only the DESKTOP. The test module moved to the end
of the file.

Four checks that were written prose became executable tests: the URL classifier (the
local shell and the server's three faces are internal, every other origin is external),
the `AGENTS.md` × `CLAUDE.md` mirror, every CI action pinned by SHA, and every document
reachable by link.

`scripts/sync-version.mjs` grew the propagation this needs; the iOS project files and
`tauri.conf.json` follow the same version.

## 0.6.19 - A ficha da App Store deixa de ser um arquivo que ninguém sabia que existia

Finding **D-DOC-10** of the September 2026 review.

> Entry body in English per `~/.claude/CLAUDE.md` (02/09/2026); the heading stays in
> Portuguese because COMMITTER derives the commit message from it.

- 🟢 **The README now lists all four documents**, `loja-ficha.md` included. That file is the
  App Store Connect listing, ready to paste, with Apple's character limits annotated — written
  on 04/08 and never linked from anywhere, in a repository whose submission is pending. The
  cost of an orphan document is not the file; it is somebody rewriting what was already done,
  which here would have meant redrafting store copy under submission pressure.

- 🟢 **New ruler `todo_doc_e_alcancavel`**, which the README itself now points at, so the rule
  and its guard are in the same place. This repo has no `docs/README.md` and does not need
  one — four documents fit in the README — but "fits in the README" only works while somebody
  keeps putting them there.

**Measured.** 6/6 green, clippy clean. Reversion: removing the document list from the README
→ red, naming `docs/loja-ficha.md`.

## 0.6.18 - O CI passa a rodar teste e clippy (que estava vermelho), e as actions ficam pinadas por SHA

Findings **F-09** and **F-21** of the September 2026 review, plus a red clippy found on the
way.

> Entry body in English per `~/.claude/CLAUDE.md` (02/09/2026); the heading stays in
> Portuguese because COMMITTER derives the commit message from it.

- 🟡 **`cargo clippy -- -D warnings` was red in this repository, and nobody could see it.**
  `clippy::items_after_test_module`: `mod tests` sat in the middle of `src-tauri/src/lib.rs`
  with `run()` below it. It was invisible because **the CI here ran only `cargo check`** —
  neither `cargo test` nor `cargo clippy`. Same family as finding F-20, which measured only
  SHVIA-DESKTOP; this repository was never measured. `mod tests` moved to the end of the
  file, with a comment saying why it must stay there.

- 🟢 **The CI now runs `cargo test` and `cargo clippy -- -D warnings`** (F-09). Without this
  the new rulers below would be decoration: a guard nobody executes is an instruction.

- 🟢 **Every `uses:` is pinned to a commit SHA**, with a comment naming the version (F-09).

- 🟢 **`AGENTS.md` and `CLAUDE.md` are byte-identical below the H1** (F-21). Both files
  already demanded this of themselves and both violated it — the diverging block was the
  "Leia também" pointer, written so that each file names the other, which **cannot** be
  identical in both. The rule was impossible to satisfy. The pointer is now symmetric and
  `agents_e_claude_sao_espelho` checks it.

**Two new rulers** in `src-tauri/src/lib.rs`: `agents_e_claude_sao_espelho` and
`toda_action_do_ci_esta_pinada_por_sha`.

**Measured.** 5/5 green (was 3 tests, and the suite was not run by CI), clippy clean — it
was red before. Reversions: one extra line in `AGENTS.md` → red; a new workflow with a loose
action → red.

## 0.6.17 - Os números que as lojas leem entram no sync, e o versionCode passa a se recusar a diminuir

Finding **F-24** of the September 2026 technical review.

> Entry body in English per `~/.claude/CLAUDE.md` (02/09/2026); the heading stays in
> Portuguese because the commit message is derived from it.

### The defect, measured with the repository at 0.6.16

| carrier | value | |
|---|---|---|
| `gen/apple/project.yml` | 0.6.8 | eight releases behind |
| `gen/apple/*/Info.plist` | 0.6.8 | idem |
| `gen/android/.../tauri.properties` | **0.2.2** | 🔴 a different numbering scheme altogether |

`sync-version.mjs` covered `package.json`, `tauri.conf.json`, `Cargo.*` and the locks — and
stopped there. `tauri ios build` regenerates part of `gen/`, but a clean clone and an Xcode
session opened by hand use what is in git: two sources of truth for the number the store
sees. The README already recorded that `gen/apple` "ficou defasado" once, missing
`NSFaceIDUsageDescription` — same family of defect.

### 🔴 The half that can actually break a release

Google Play refuses a build whose `versionCode` is not greater than the last published one.
Deriving it from semver is easy; deriving it *safely* is the point.

The scheme is `major*1_000_000 + minor*10_000 + patch*100` — room for 99 minors, 99 patches,
and a spare hundred per patch for re-submissions of the same version, which is exactly the
case that makes people hand-edit the file and lose sync in the first place.

And the script **refuses to write a lower code**, exiting 1 with the reason. Writing it would
produce a build the Play Console rejects, and submission is the most expensive moment to
discover that.

The old `versionCode` was 2002; the derived one is 61600 — it goes up, so nothing is
stranded.

### `--verificar`, and the loop it closes

0.6.16 added CI for this repository and its comment said, explicitly, that version checking
was left out **because this script had no check mode** — putting the step in before the
script existed would be a CI that pretends to measure, which is finding F-24 itself rather
than its fix.

The mode now exists, the step is in the workflow, and that comment was rewritten to describe
what the file does. A comment that survives the thing it describes is how doc-versus-code
drift starts.

Measured: a carrier out of step exits 1 and names the file; a `versionCode` that would
decrease exits 1 and says why.

## 0.6.16 - O repositório ganha CI, e a primeira coisa que ele mede são os advisories do Rust

Findings **G-24** (no CI anywhere) and **DEP-3 / F-31** (advisories never measured) of the
September 2026 technical review.

> Entry body in English per `~/.claude/CLAUDE.md` (02/09/2026); the heading stays in
> Portuguese because the commit message is derived from it.

### 🔴 The `time` pin had a vulnerability, exactly where F-31 said it would

`time = "=0.3.41"` — documented debt because of `wry`'s `cookie` — carried
**RUSTSEC-2026-0009**, a stack-exhaustion DoS. F-31 called this "the typical case where an
advisory would go unnoticed", and it was right.

The pin **moved with no code change**: `=0.3.47` resolves and `cargo check` passes. The
comment said "remove when wry/cookie accept the new `time`"; that had already happened and
nobody re-checked.

### The CI, and what it deliberately leaves out

`.github/workflows/ci.yml` runs `cargo deny check advisories` and `cargo check --locked` on
the host target. Building for Android/iOS needs SDK, keystore and provisioning — an
infrastructure decision on its own, and a CI that only runs the expensive thing does not run.

⚠️ **Version checking is absent on purpose**: this repository's `sync-version.mjs` has no
`--verificar` mode (the DESKTOP one does). Adding the step before the script exists would be
a CI that pretends to measure — which is finding F-24 itself, not its fix.

`src-tauri/deny.toml` carries sixteen documented exceptions for Tauri's GTK3 tree and one for
`quick-xml`, which ships in the binary and is pinned by `plist`. Each entry has a written
reason: an exception is debt with a reason and a way to re-check it.
