# ShvIA Mobile documentation

The handbook describes the implementation reviewed on 15 October 2026 and
rechecked against `master` at 0.7.14 on 5 November 2026. Source inspection,
automated checks, signing, installation, store approval and production delivery
are separate kinds of evidence. Work in open pull requests is not described as
shipped.

## Current handbook

| Document | Use it for |
|---|---|
| [Current state](current-state.md) | Architecture, platform matrix, native commands, local data and limits |
| [Protected drafts](storage.md) | Storage boundaries, platform keys, recovery and device checks |
| [Development](development.md) | Clean checkout, toolchains, host checks and native development |
| [Integration](integration.md) | Web/Desktop/Workspace ownership, Remote Code and cross-service contracts |
| [Operations](operations.md) | Versions, generated projects, signing, binary inspection and distribution |
| [Smoke test](smoke-test.md) | Device checklist and evidence record for each candidate |
| [Brand](brand.md) | Shield assets, regeneration and the icon seal |

## Decisions and dated publication records

| Document | Status |
|---|---|
| [Decisions](decisoes.md) | ADR history; later notes and this handbook qualify old implementation claims |
| [TestFlight checklist](testflight-checklist.md) | July–September submission history; use Operations for the current procedure |
| [App Review Notes](app-review-notes.md) | Dated copy and claim checks, including the text prepared for 0.7.6 |
| [Store listing](loja-ficha.md) | August draft; account-access claims need updating before reuse |
| [12 August rejection](rejeicao-20260812.md) | Original message and response evidence |
| [10 September rejection](rejeicao-20260910.md) | Original message and public sign-up/review-copy mismatch |
| [Xcode 27 investigation](xcode27-release-build.md) | Historical 2.11.x workaround; the recorded 2.12.1 build did not require it |

The [roadmap](../.continue/escopo-mobile.md) retains unfinished work. A dated
checkbox is not a current store/device query. Documentation does not complete a
feature or justify deleting its proposal.
