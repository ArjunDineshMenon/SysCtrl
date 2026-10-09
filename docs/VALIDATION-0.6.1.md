# SysCtrl 0.6.1 partition editor validation

## Implementation and limits

This release adds a modal partition editor, draggable edges, keyboard edge/move proposals, a size slider, unallocated-space drive creation and adjacent-right extension. Online actions use the existing Windows backend and exact-confirmation flow. The backend storage commands and protection policy are unchanged.

Left-edge changes and partition moving are explicitly non-executable recovery previews. The nonadjacent-space route explains intervening moves, including protected partitions, but does not copy data, schedule a reboot or authorize execution. Recovery relocation and Windows migration remain unimplemented. No zero-data-loss or MiniTool/AOMEI parity claim is made.

## Local verification

- Product configuration, aligned application versions, TypeScript production build and 22 unit tests passed. Seven geometry cases cover adjacent gaps, left/right move order, overlapping move proposals, protected blockers, invalid layouts and native resize bounds.
- All 31 app browser workflows passed, including existing monitoring/tuning/donation tools and eight new popup cases. After final visual styling, the eight popup cases passed again.
- All five website workflows passed. The new release copy is gated by published manifest version, so the live 0.6.0 site does not claim an unpublished editor.
- Donation QR retains the exact original payment payload at full size and four display sizes. The canonical logo is unchanged.
- Release metadata tests passed. Mouse-drag and narrow-window screenshots were inspected; popup fields follow the existing theme.
- Initial test failures exposed Strict Mode cleanup/focus restoration, duplicate component keys and discarded asynchronous extension checks. These were corrected before the passing test runs.
- No real user disk mutation, recovery boot or installer/UAC launch was performed locally. Browser tests use explicit fixtures; they do not establish physical disk safety.

## Release verification

Release source is `47f2cb19b1ee11080c39383dc60334cafa03414a`, immutable tag `v0.6.1-beta.1`. Release workflow `37892081506` passed all jobs: Windows (45 native tests plus the disposable VHD test), Linux (47 native tests), macOS (45 native tests and universal build), and browser (31 app cases, five website cases, six asset/account/download-worker tests).

The Windows VHD acceptance test completed in 188.21 seconds. Create/format, typed-confirmation rejection, size assessment, online scan, non-formatting rename, media-aware optimization, open-file protection, stale-layout rejection, growth/shrink, drive-letter change, format and delete passed. Marker data survived the supported non-destructive actions; physical disk layouts were unchanged and the owned VHD was detached.

All four private installers were downloaded with verified size and SHA-256, then mirrored and anonymously downloaded with matching bytes: EXE 4,652,465 bytes; DEB 8,074,688 bytes; universal DMG 12,689,302 bytes; AppImage 86,407,672 bytes. Old immutable objects remain available. The public manifest was changed only after all four new objects passed verification.

The final Site is version 14, source `f442858835b335fc9ca56567703c55e38d649a6a`, deployment `appgdep_6ac889de02b88191aa38556ed69f325f` (succeeded, environment revision 4), at `https://sysctrl.arjundineshmenon1.chatgpt.site/`. Its 0.6.1 website passed all five local browser workflows and six asset/account/download-worker tests before publication. Live verification passed all 10 pages, the exact 0.6.1 manifest, all four installer links, OS selection, actual Windows download hash, source-reference absence, and QR reveal/hide with exact decoded payload at 375 and 1440 pixels. The new popup guide and 0.6.1 release heading were verified. A separate final download gate verified all four anonymous installer bodies again.

Original-address workflow `37894073759` succeeded from publication commit `4fe77f036405fefef590ed6800a341e419bb96a4`, including its remote installer-integrity gate. Live verification at `https://arjundineshmenon.github.io/SysCtrl/` then passed the same 10-page, current-manifest, four-link, chooser, actual Windows download, popup-guide/changelog, source-reference and mobile/desktop QR checks. Both website addresses offer the same four verified 0.6.1 installers. The source repository remains private.

## Remaining acceptance

Physical disk hardware, power-loss recovery, partition copying, recovery boot, clean installs and OS migration are not certified. Linux/macOS receive the current monitoring build; partition management remains Windows-only. Installers remain unsigned; macOS is not notarized. Payments and paid activation remain disabled.
