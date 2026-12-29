# Device smoke test

Run on the exact candidate build. A simulator covers some layout/biometric cases;
physical devices are needed for camera, microphone, cookie persistence, APNs and
real lifecycle evidence. See [Development](development.md) for installation and
[Operations](operations.md) for candidates. This checklist claims no new acceptance.

## Evidence record

```text
Date/time and tester:
Commit / shell version / build number:
Artifact checksum / installation route:
Device / OS / WebView:
Hosted Web / Workspace version when relevant:
Network (Wi-Fi, cellular, VPN):
Account role (no passwords, API keys or device tokens):
Per check: PASS / FAIL / NOT RUN, observed result, evidence and issue link.
```

## Common flows

| Check | Expected observation |
|---|---|
| Cold start | Shield splash/version, then hosted Web without a native error page |
| Version display | Splash shows `v<shell>`; Web's top bar shows `v<web> · app <shell>`, matching the evidence record |
| Offline startup | Retry and "Abrir mesmo assim" respond; restored network triggers retry |
| Network loss in Web | Offline probe/recovery UI; reconnect/reload without duplicate banners |
| Login/restart/logout | Intended cookie/account persists; logout removes access |
| Streaming | Response arrives progressively; test cellular and Wi-Fi |
| Projects/history | Correct existing project/conversation, usable long/touch content |
| Read aloud | Installed language/voice works or its absence is recorded |
| Microphone | Permit, record and transcribe; denial leaves other features usable |
| Attachments/camera | Select file/photo and upload; cancel/deny remains usable |
| Export | Save/open text, PDF/image and compare contents; cancel reports no success; repeat name |
| Keyboard/rotation | Accessible composer, safe areas, scrolling and landscape |
| Widget and preview | Ask for a small interactive panel: it draws in the answer, and the system browser does not open. In an `html` block, **Visualizar** shows the page |
| Approvals (iPhone) | «Aprovações» in the chat opens the list in the app; **Chat** there comes back |
| Refused save | With a save window open, or a file over 50 MB: the page says that it was not saved, and never «Baixado» |
| External link | System browser, including landing and GitHub repositories |
| GitHub connection | Password/2FA round trip returns to the same account; test SSO separately |

Android needs real permission prompts and document-provider export. CI's merged
manifest checks do not execute these flows.

For iOS export, use disposable files in a test app container. Place an existing
document under the suggested export name: the command must report a collision
without opening a sheet or changing that document. With a free name, verify the
exported contents and suggested name, cancellation cleanup, and another export
after the sheet closes. A second request while the first sheet is open must fail
without replacing the first sheet or its contents. Host tests cover the staging
filesystem and guard; these native observations still need the candidate build.

## Biometrics and lifecycle

1. In a fresh test state with biometrics enrolled, enable the offer and authenticate.
   In another fresh state, decline and verify the remembered choice. Do not clear a
   user's real app data for testing.
2. With the lock enabled, cold-start and background/foreground; the gate asks again.
   Cancel/fail/retry; disabling after failure requires authentication.
3. Test the device-credential fallback with the lock on (0.7.12). Fail Face ID until
   it locks out, relaunch: the gate must ask for the iPhone passcode and stay closed
   without it. Remove the enrolled biometrics in Settings, relaunch: same. On Android,
   do the same with the fingerprint and the screen-lock PIN. Turn the device passcode
   off entirely, relaunch: the app goes in (no lock is possible there).
4. Return from a file picker with a selection and after cancellation; on Android the
   one-resume exception should preserve the result. Then background normally and verify
   relock. On the iPhone, attach a file, leave the app and come back: Face ID is asked.
5. Verify the intended path returns after unlock. Type a few lines in the chat, leave the
   app, come back and unlock: the text is in the composer of the same conversation. With a
   file attached, the text returns and the page asks for the file again.
6. With the lock on and a conversation open, open the app switcher: the card shows «ShvIA»
   and no conversation, also with Settings open over the chat. Pull the control center down
   and up: the page is back where it was, with the text being typed.

The iOS 27 scene correction needs testing on that OS; a successful archive does
not prove the lifecycle event reaches the gate.

## iOS APNs

With the server not collecting tokens (the default), a fresh install must show no question
about notifications, at sign-in or in the chat. With it on, the chat asks once.

Pending approval (0.7.18, with the server's switch on). Leave a command waiting in Code for
45 seconds with the phone locked:

1. The notice shows the project and not the command.
2. Hold it and tap **Negar**: the phone asks to be unlocked, the notice goes away, and the Code
   screen applies the refusal within seconds. Repeat with the app closed from the app
   switcher, and after restarting the phone, unlocking it once and not opening the app: until
   0.7.18 nobody answered there.
3. Tap another one with the lock on: Face ID is asked **before** the request appears. Repeat with
   the app closed, and signed out.
4. Refuse one that was already decided on the computer: a second notice says so.
5. Airplane mode, then **Negar**: a second notice says that it was not refused.
6. Sign out in the app. A new approval does not reach the phone.

On the signed candidate, record permission grant/denial, server registration
without copying the device token, and controlled delivery in foreground,
background and terminated states. Test taps when logged in, logged out, locked
and during GitHub OAuth. Match the signed entitlement to the server environment.
A token alone does not prove production delivery. Android FCM is unimplemented.

## Remote Code continuity

When enabled by the deployed Web/Workspace pair, open an existing remote project,
identify its repository/session and read an existing file. Send a turn, verify
engine/model provenance, events and changes; move to a second device and resume
the same project/session with consistent files/history. Record takeover/lease
prompts. The phone must not start a local CLI or treat its export shim as Desktop.
See [Integration](integration.md).

Keep evidence dated by build/platform. Historical [roadmap](../.continue/escopo-mobile.md)
and [publication](testflight-checklist.md) checkboxes do not close this candidate.
