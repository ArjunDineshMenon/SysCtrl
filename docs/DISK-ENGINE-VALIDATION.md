# Custom disk backend: implementation and validation status

This document is a development record, not release approval. Published downloads have not been replaced by this candidate. This laptop's disks and hardware settings remain read-only; tests write ordinary disposable files only.

| Layer | Implemented / exercised | Outstanding |
|---|---|---|
| Byte copier | Actual left/right copying, overlaps, partial chunks, staged scratch, verified checkpoints | Physical flush/power-loss behavior, scalable hashing |
| Image transaction | GPT CRCs, geometry, GUID retention, backup/primary commit, NTFS boot-field patches | Real NTFS health, boot references, 4K GPT fixtures |
| Failure tests | 25 copy callbacks per direction, torn destination, damaged newest journal, corrupt scratch, stale image, 19 metadata callbacks and torn GPT write | Process-kill and storage power-loss coverage, lost/torn completion marker recovery |
| App planner | Saved drafts, shrink/create, ordered move/extend, Undo/Discard, native validation against fresh inventory | Authoritative offline NTFS limits and authenticated executable batches |
| Windows adapter | Fixed NTFS resize/format protocol and guarded raw provider compile; signed job validation has file tests | Recovery executor integration, real NTFS tests and VM verification; provider accepts QEMU WinPE only |
| Recovery boot | Not implemented | Locally prepared supported image, safe internal/optional USB storage, persistent boot path, restart, resumable progress, final boot/WinRE validation |
| Release | Blocked in publication script | Disposable NTFS tests, bootable VMs, dedicated hardware, installer checks |

The image console executable is a separate development tool with no WebView dependency. It is **not yet a WinPE-validated recovery application**. Windows and WinRE movement are unavailable on physical devices. Partition previews do not imply execution support.

The UI does not require a data-backup declaration for saving or reviewing a draft. Future execution must permit the user's chosen backup warning/override while still requiring safe scratch and recovery storage. USB is optional; lack of any safe recovery location must block execution.

Tuning navigation and the CPU/GPU new-write IPC endpoints are removed. Settings retains reviewed CPU policy restoration and GPU driver-default restoration, including legacy memory offsets. GPU defaults are not the user's original settings and may partially fail. No restoration is performed automatically or as part of these tests.

## Reproduce

```text
cargo test --manifest-path disk-engine/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml --bin sysctrl
npm run build:ui
npm test
npm run test:e2e
npm run test:release
```

The existing elevated disposable-VHD test stays ignored on this laptop. Passing mocks, image fixtures or UI tests does not satisfy the physical validation gate. See `disk-release-readiness.json` for explicit publication blockers.

## Local verification, 2026-10-12

- Windows disk-engine tests: 14 passed, including the actual console executable's confirmed apply and right/left relocation sequence.
- Native app tests: 67 passed; 1 elevated disposable-VHD test intentionally ignored.
- UI unit tests: 25 passed. App browser suite: 30 passed initially; the one outdated navigation assertion was corrected and its targeted rerun passed (31 cases covered).
- Website browser tests: 5 passed. Website asset/account/download tests: 6 passed. Release tests: 6 passed.
- App and website builds, native and engine Clippy checks, product configuration and QR payload verification passed.
- No native app GUI/UAC launch, disk writes, restart, deployment or new public installer publication performed. Engine writes were limited to generated temporary image files.

## Next engineering milestone

2026-10-13 checkpoint: the native recovery worker now has a durable sequential executor, signed-job loading, GPT creation/relocation, fixed NTFS operations, and persistent boot preparation/restoration code. The image/executor/signing suite passes 23 tests; executor OS responses are mocks. A static-runtime worker builds. Microsoft evaluation media matches the published SHA256, and QEMU/ADK/WinPE tools are prepared locally. The complete VM restart workflow has not yet passed.

The current Windows VM executor requires an offline target and a journal on a different untouched internal disk or optional USB. This avoids mounting a partly moved NTFS volume during recovery. Same-disk raw checkpoint storage is still an implementation milestone, not a universal USB requirement. Production physical writes remain disabled; this checkpoint must not be advertised as complete disk management.

The provider refactor now uses immutable source/destination chunk manifests, two scratch banks, and full checkpoint verification only at startup/resumption and completion. The completion marker is a redundant journal. Signing, storage-range rejection and torn-record tests bring the image/signing suite to 18 passing tests. Windows API compilation is recorded separately from real NTFS or boot validation. Physical execution remains restricted to QEMU WinPE while integration proceeds.

Implement a tested offline Windows volume adapter with current supported-size discovery, exclusive locking, NTFS shrink/grow/format, hibernation/encryption refusal and per-operation results. Then integrate the mover with an authenticated recovery job, persistent recovery boot management and completion verification in disposable bootable VMs. Do not expose physical relocation merely by opening a raw disk handle in the current file prototype.
