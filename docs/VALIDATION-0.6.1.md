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

Cross-platform build, disposable Windows VHD validation and public download publication are pending. Retain the existing public manifest until every new installer has been built, downloaded, mirrored and anonymously verified with matching byte count and SHA-256.

## Remaining acceptance

Physical disk hardware, power-loss recovery, partition copying, recovery boot, clean installs and OS migration are not certified. Linux/macOS receive the current monitoring build; partition management remains Windows-only. Installers remain unsigned; macOS is not notarized. Payments and paid activation remain disabled.
