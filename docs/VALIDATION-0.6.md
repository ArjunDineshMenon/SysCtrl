# SysCtrl 0.6.0 beta validation

## Delivered Windows storage tools

- On-demand, read-only NTFS resize assessment with current provider bounds, alignment, adjacent partition boundaries, and explanations for left/distant unallocated space or recovery blockers.
- A maximum-size shortcut that fills the resize form without submitting a write; stale checks are discarded on refresh or selection change.
- Selectable partition maps and a separate free-inside-volume column.
- NTFS/exFAT label changes without formatting, confirmed by Windows readback.
- Windows-selected drive optimization and online NTFS scan-only checking. No forced SSD defragmentation, automatic repair, reboot, or retry.
- Bounded provider warnings shown separately from completion messages. Windows Storage CIM cmdlets reject `WarningAction Stop`; warning capture preserves structured IPC and reports the actual warning instead.
- Existing exact confirmation, expiry, current layout/identity guards, fresh native validation, one global mutation lock, and close/navigation protection remain in force.

## Local checks

- Production TypeScript/Vite build, 15 frontend unit tests, configuration validation, exact donation-payload checks at full/display sizes, and four release-metadata tests passed.
- Windows Rust formatting, Clippy with warnings denied and 45 native tests passed; the administrator-only disposable VHD test is deliberately not run on the owner's computer.
- The full 22-test app browser suite and five-test website browser suite passed before the provider-warning correction. After that correction, all eight focused disk/maintenance browser cases passed, including visible warnings and no automatic retry. The release workflow reruns the complete 23-test app suite and five website cases against the corrected source.
- A non-elevated Windows debug app passed native WebView checks for real telemetry, process IPC, disk inventory, tuning discovery, rejected unconfirmed writes, donation reveal, settings and navigation. Original settings were restored. A separate native resize-inspection check returned the selected real partition identity and refused size recommendations without the required access. No valid hardware/disk mutation was submitted; owned debug processes were stopped.
- Website asset/account/download-worker tests passed. The QR and canonical vector logo are unchanged.

## Release verification

Native release source: `f79d91a97ded0f75cbfb3165638a5e6d8b9d0bf5`, immutable tag `v0.6.0-beta.1`. Private release workflow `37817241849` passed all jobs on 2026-10-08: Windows (45 native tests plus the real VHD integration test), Linux (47 native tests), macOS (45 native tests and universal build), and browser validation (23 app workflows plus five website workflows).

The 195-second Windows VHD test passed create/format, resize assessment, NTFS scan, rename, optimization request, open-file protection, stale-layout rejection, grow/shrink, drive-letter change, format and delete. Marker data was preserved for the non-destructive operations. Physical disk layouts were unchanged; the fixture was detached and its owned files removed. The original Windows warning-action incompatibility was caught before publication and corrected before this successful run.

All four private release installers were downloaded and their byte counts and SHA-256 hashes verified: Windows EXE 4,646,451 bytes; Linux DEB 8,068,848 bytes; Linux AppImage 86,407,672 bytes; universal macOS DMG 12,677,717 bytes.

All four installers were mirrored and anonymously downloaded with matching size and SHA-256. The deployed Site is version 12, source `4c1ce55bc7cb06759fb9e9beb21e1ef495b36b0b`, deployment `appgdep_6ac7d7ae30f8819194e013a5762adea3` (succeeded, runtime environment revision 3).

The final 0.6 website passed all five local browser/accessibility workflows and six asset/account/download-worker tests. Live verification at `https://sysctrl.arjundineshmenon1.chatgpt.site/` passed all 10 pages, the exact intended manifest, all four installer links, the OS chooser, actual Windows installer bytes, source-reference absence, and QR reveal/hide with exact decoded payload at 375 and 1440 pixels. The new disk guide and 0.6 changelog headings were checked live.

The original website was published successfully by Pages workflow `37819721335` from publication commit `5f12fd9`. Its remote download-integrity gate verified the new installer mirror before deployment. Live verification at `https://arjundineshmenon.github.io/SysCtrl/` then passed the same 10-page, exact 0.6 manifest, four-link, OS chooser, real Windows-download hash, new guide/changelog and mobile/desktop QR checks. Both website addresses offer the same four verified 0.6 installers; older immutable objects are preserved.

## Limits

This is an unsigned development beta. Physical disk hardware, power-loss recovery, clean installations and migration/boot tests are not certified. macOS remains unnotarized. New disk operations are Windows-only and conservative about encryption and unsupported layouts. Nonadjacent move/merge, Windows-to-SSD migration, cloning and recovery are not implemented. The owner confirmed recovery-mode support for the offline milestone documented in [DISK-MANAGEMENT.md](DISK-MANAGEMENT.md). No zero-data-loss or MiniTool feature-parity claim is made. Payments and paid activation remain disabled.
