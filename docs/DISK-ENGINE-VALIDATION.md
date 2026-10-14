# Custom disk backend: implementation and validation status

This is a development record, not release approval. Work stays on `sysctrl/custom-disk-backend`. Published downloads have not been replaced. This laptop's physical disks, boot configuration and tuning settings remain unchanged.

| Capability | Implemented code | Image/mock validation | Disposable Windows VM validation | Physical validation |
|---|---|---|---|---|
| Direction-aware relocation, including overlaps | Block-device copier, chunk manifests, two scratch banks, verified writes and redundant journals | Passed in both directions, including injected interruption and torn writes | Real 256 MiB NTFS data partition moved in both overlap directions and relocated left; wider matrix pending | Not performed; writes disabled |
| GPT creation and relocation | Reciprocal GPT/CRC validation, protected partition refusal, preserved GUIDs/attributes and staged metadata commit | Passed, including 512/4096-byte sectors and interrupted metadata commits | Six-operation data-disk fixture passed; closed image GPT independently checked | Not performed |
| NTFS resize and format | Fixed JSON Storage-provider adapter, fresh supported-size limits and readback | State-machine mocks passed; mocks do not validate NTFS | Actual 512→256→512 MiB resize and 128 MiB NTFS creation passed | Not performed |
| NTFS relocation metadata | Primary/backup boot-record checks and hidden-sector relocation patches | Synthetic NTFS fixtures passed; not a complete NTFS checker | File SHA256, security descriptor, alternate stream and boot records passed for the data fixture | Not performed |
| Draft and immutable approval | Saved drafts, ordered move/extend batches, Undo/Discard, fresh geometry digest, expiry and exact confirmation | Native planner/review tests and browser mocks passed | Real app-to-recovery sequence pending | Public scheduling disabled |
| Recovery preparation and boot | Signed job, WIM-bound trust, administrator-protected files, persistent boot default, cancellation and completion interfaces | Approval/journal tests passed; Windows compilation passed | Serviced WinPE image boots and BCD fixture readback passed; installed-Windows boot flow pending | Not performed |
| Interrupted jobs | Durable operation intent, verified checkpoints, explicit failed-job retry, no assumed whole-batch rollback | Fault injection passed; missing/unconfirmed journal refuses execution | Abrupt worker exit during a real overlapping move resumed successfully; VM power-loss and wider matrix pending | Not performed |
| Final Windows completion | GPT/NTFS readback, running loader identity and created-volume drive-letter assignment | Compilation passed; finalization uses final projected geometry | Actual Windows restart and WinRE verification pending | Not performed |
| Cross-process serialization | Named Windows kernel mutex across SysCtrl app/worker | Competing-thread/process refusal and release tests passed | Abandoned-process and reboot failure coverage pending | No claim to exclude other administrator tools |
| Scratch/recovery storage | Preallocated, move-bound scratch on a different untouched disk | Reservation, mismatch and resume tests passed | Separate virtual disk or optional USB only | Same-target-disk raw checkpoint storage unfinished |
| Public release | Publication gate remains blocked | Existing release/configuration checks recorded separately | Installer/reboot acceptance gates pending | Dedicated driver, Secure Boot and interruption tests required |

## Verified checkpoint, 2026-10-14

- Disk-engine suite: 35 tests passed with all features, including isolated child-process lease, read-only volume-GUID/device mapping, Windows protective-MBR and interrupted-resize geometry tests. These tests do not prove real NTFS relocation or Windows bootability.
- Native app: 67 tests passed; one elevated disposable-VHD test intentionally ignored. No physical layout writes were run.
- UI production build and native Clippy passed. Six targeted recovery browser cases passed, including preparation/scheduling failures; browser native commands are mocked.
- A static native worker runs in a locally serviced x64 WinPE QEMU guest with WMI, NetFx, Scripting, PowerShell, StorageWMI, SecureStartup and WinReCfg packages. The latest probes exercise storage identity, OfflineAll policy, NTFS limits and the dirty-volume ioctl. Boot inspection has not yet been validated against an installed Windows system store.
- Microsoft evaluation ISO SHA256 was checked against Microsoft's published value. The user explicitly accepted its evaluation licence on 2026-10-14, and deployment is running in the disposable QEMU guest. An installed-Windows boot or recovery round trip has not yet passed.

The standalone DVD probe has no installed Windows disk. Its system-BCD-open failure is retained as evidence, not treated as successful boot validation. An isolated BCD file with a known loader/default/timeout now tests the same reader. The reader uses keyed WMI objects with enabled privileges instead of invoking returned embedded objects. A conservative emulated CPU is used after one earlier guest PowerShell startup access violation; this does not establish the cause of that failure.

The closed `recovery-probe-run-v6` overlay contains successful native readbacks: offline/readonly 4 GiB disk identity, healthy unencrypted NTFS, dirty flag clear, supported-size minimum 1,711,947,776 bytes, and the expected fixture loader with timeout 7. These results were extracted only after the VM stopped and exclusive access to its qcow2 file succeeded. This validates real WinPE discovery and BCD-file reading, not installed-Windows boot restoration or NTFS writes.

A prepared job is never permission to execute. Both the worker and reusable executor reject missing, preparing or merely prepared journals before writes. A real confirmed scheduling checkpoint is required. Finalized new-volume letters are applied in the installed Windows environment because WinPE drive letters do not establish the installed system's drive-letter mapping.

## Remaining integration work

1. Validate boot-store inspection, preparation, persistent recovery boot, cancellation and interrupted boot restoration in the installed disposable Windows VM.
2. Expand the passed data-disk fixture to multiple intervening partitions, 4096-byte sectors, failures and filesystem checks; validate installed-Windows bootability separately.
3. Verify WinRE registration and boot references after Windows/recovery-partition movement. Existing registration code is not sufficient release evidence.
4. Implement pinned same-target-disk raw checkpoint storage. The current native provider requires a separate surviving internal disk or optional USB; USB is not universally mandatory.
5. Test process/VM interruption at copying, journaling, filesystem, GPT and boot transitions. Pre-target-write preparation failures and orphan boot-entry cleanup also need coverage.
6. Validate spare physical hardware, storage drivers, sector sizes and Secure Boot; then check installers before any public publication.

No automatic whole-batch rollback is promised. Cancellation after writes begin remains unavailable until a proven boot-safe boundary is implemented. A backup warning can be acknowledged without declaring a backup, but cannot replace mandatory surviving recovery storage and scratch.

## Real NTFS storage fixture

The `recovery-lab` Cargo feature adds a separate `sysctrl-storage-lab` executable; normal app builds exclude it. It accepts only the explicitly labelled disposable QEMU 8 GiB data disk and a separate 4 GiB tools/journal disk. It signs a fixed six-operation job, reserves scratch and uses the same native storage executor as production. Its wrapper omits Windows boot operations and records `windows_boot_verified: false`; a passing storage fixture cannot authorize a production release.

The first fixture (`.tools/storage-lab-run-v1`) stopped in initial `Format-Volume` setup with StorageWMI error 4, before the signed batch began. Its screen and images are retained. The second fixture uses a fresh image/overlay, explicit RAW-volume access paths before formatting, and earlier transcript/error capture. Its recorded output, final layout, file SHA256, security descriptor and alternate stream still need verification. No host disk is passed through. Its sequence is shrink → overlapping move right → overlapping move left → relocate left → grow → create/format NTFS. This does not cover Windows-volume movement or crash recovery.

Fixture v2 completed initial partition creation/formatting but stopped in test-stream setup because .NET rejected the alternate-stream path. The harness now uses PowerShell's NTFS `-Stream` interface. Fixture v3 reached the native engine, which refused the Windows-generated saturated protective MBR length on the 8 GiB disk. The parser now accepts either the bounded protective length or the Windows `0xffffffff` sentinel, while still requiring a single non-active protective entry, reciprocal valid GPT and physical geometry. Two targeted regression tests passed, including image relocation and hybrid/malformed-entry refusal.

Fixture v4 entered the signed executor and correctly refused the initial hardcoded 128 MiB shrink target as below the actual NTFS allocation limit. The fixture now queries and records the supported minimum, chooses a larger aligned target and refuses to test shrink when the measured limit does not leave room. It never substitutes free-byte estimates or weakens the production boundary check. Its final growth target returns the relocated data volume to 512 MiB.

Fixture v5 passed all six real operations in QEMU/WinPE on 2026-10-13, using an 8 GiB, 512-byte-sector virtual data disk and a separate journal disk. NTFS reported a 231,649,280-byte minimum; the approved target was 268,435,456 bytes. The sequence was 512→256 MiB shrink at offset 512 MiB, overlapping right move to 513 MiB, overlapping left move back to 512 MiB, relocation to 256 MiB, growth to 512 MiB and creation/format of a 128 MiB partition at 1024 MiB. Every operation returned verified readback. The guest then compared file SHA256, SDDL and alternate-stream content and shut down successfully. The storage report explicitly records `windows_boot_verified: false`.

After exclusive access confirmed that QEMU had stopped, the journal/data images were converted and evidence extracted. `scripts/verify-storage-lab-evidence.py` independently verified both checksummed final journal slots, reciprocal GPT headers/table CRCs, projected geometry, retained partition identity, primary/backup NTFS boot records and extracted file SHA256 `AED9D1DE83E812D6B5B9CEB8B8A7D919895EA84F0548B690F25184EEAED18C9A`. Guest ACL/stream comparisons passed; the independent script does not claim a full NTFS allocation check. Retained evidence is in ignored `.tools/storage-lab-run-v5`. Code on that media includes the `dbf2ddf` backend fixes; the later readable-progress change does not alter copying or verification. This is one successful data-partition batch, not crash/reboot or physical validation.

Raw GPT completion calls `IOCTL_DISK_UPDATE_PROPERTIES` on the approved offline target, refreshes the Storage provider and compares all cached partition GUIDs/types/offsets/sizes with reciprocal GPT before mounting. An inconsistent cache stops with the disk offline. This sequence passed the data fixture. Boot verification maps observed volume GUIDs to NT device paths and checks Windows/WinRE BCD device bindings, the recovery sequence and enablement; these checks have not yet passed installed-Windows validation.

The interrupted-resize preflight now checks primary/backup NTFS boot records before mounting. Only the current partition size or the signed resize's known before/after filesystem sizes can be considered, and a filesystem must fit within the current GPT region. A synthetic interruption test passes for a valid smaller filesystem inside the original partition, rejects an oversized filesystem and rejects a corrupt backup record. Equal partition size with short filesystem readback now retries `Resize-Partition`; provider acceptance/readback in that interruption state remains a VM test requirement. This is boot-record geometry validation, not a complete NTFS checker.

The Windows evaluation launcher requires an explicit licence-acceptance switch. After the user's acceptance, it was run with that switch and recorded the consent in its local VM record. It checks available virtual-memory headroom, at least 1 GiB initially free physical memory and at least 32 GiB free workspace storage. The 4 GiB guest may use the host's existing paging; the launcher does not change host memory settings. It writes only fresh workspace virtual disks and exposes no networking, shared folders or physical devices.

The development-only storage runner supports a deliberately abrupt process exit after 16 MiB of verified copying in the overlapping right move. It flushes an evidence marker, exits without Rust unwinding or an error-state journal write, then the harness invokes a separate process to resume the existing signed job, scratch and redundant journals. It refuses missing confirmation records or changed disk/journal identities. The observer is compiled only with `recovery-lab`; default worker/app builds contain no injection interface. The fresh `storage-interruption-run-v1` fixture passed. Its extracted transcript records the abrupt exit at 16,777,216 of 268,435,456 bytes and separate-process resumption. All six final operation readbacks, file SHA256, SDDL, alternate stream, GPT/NTFS boot records and both final journal slots passed; the extracted approval's signature and digest also verified. Evidence was collected after process exit and exclusive image-open checks into `.tools/storage-interruption-collected-v1`. This does not simulate VM power loss, an interrupted Storage-service call, or Windows boot restoration.

The fixed PowerShell bridge now sends and receives UTF-8 and contains its helper tree in a Windows kill-on-close job object before supplying any script/request. If containment fails, it terminates the waiting child and refuses the operation. Five targeted helper cases pass: Unicode round trip, useful silent-exit errors, lifetime-handle closure, abrupt caller exit and the isolated child probe. These run harmless scripts on the host, with no storage/boot mutations. Job-object cleanup is not proof that an already submitted Windows Storage-service operation stopped; its filesystem state must be reconciled and the interruption matrix still applies. The running interruption media predates this helper containment change.

The lab launcher accepts `-DataSector 4096` for a labelled data-only fixture, and the fixture/independent verifier use its observed sector size. The blank-disk guard reads aligned first/last MiB blocks instead of issuing a 512-byte read on a 4096-byte device. Clippy and static builds pass. No real 4096-byte-sector NTFS operation has passed yet. After the original memory blocker, the launcher gained an explicit 2 GiB storage-only WinPE option and host memory reserve. Full Windows remains 4 GiB. Neither setting implies a customized WinPE memory configuration has been validated.

Two subsequent IDE controller configurations exited before WinPE: QEMU first required discard granularity divisible by 4096, then reported that IDE requires 512. The 4096-byte fixture now uses emulated NVMe instead; its exact controller/namespace configuration passed a halted 64 MiB QEMU startup check, then that smoke VM was stopped. This is controller construction evidence only. The storage fixture now resolves its labelled disk number, verifies the kernel-observed serial/size/blank bounds, and binds the signed batch to GUIDs instead of assuming that NVMe is disk 0. Invalid disk numbers and execution outside the recovery environment are refused. No unrelated host process was stopped.

The Windows deployment leaves an intentional gap before the Windows partition for future left-move tests without relocating EFI/MSR. `start-installed-windows-lab.ps1` checks the original closed deployment's identities and geometry, extracts the guest's completion marker/log from the journal image, and creates fresh Windows/journal overlays before boot. It does not boot a live source or overwrite its baseline. A live-source refusal test passed before creating output files. Actual installed-Windows boot remains pending deployment completion; recovery boot, Windows/WinRE moves and final completion are not yet verified.

`verify-job APPROVED_JOB TRUST` provides read-only signature verification and explicitly reports `scheduled: false`. A targeted executable test passes for a valid approval, checks that it creates no scheduling files, and rejects tampered or malformed input. `collect-storage-lab.ps1` refuses a live recorded process, requires exclusive image access, creates fresh conversion/evidence outputs, verifies the approval and independently checks GPT/NTFS/journals/file content. It passed on both the original and interruption fixtures. The checker also binds both journal slots to the extracted trust digest and checks the protective MBR; it does not treat signature validation as scheduling permission.

Tuning navigation and new-write endpoints are removed. Reviewed restoration of previously applied CPU/GPU settings remains available; no restoration runs automatically. OS migration and Linux/macOS disk writes remain outside this release.

## Reproduce

```text
cargo test --manifest-path disk-engine/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml --bin sysctrl
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
npm run build:ui
npm test
npm run test:e2e
npm run test:release
python scripts/verify-storage-lab-evidence.py .tools/storage-lab-run-v5/results .tools/storage-lab-run-v5/data-final.raw --sentinel .tools/storage-lab-run-v5/file-check/sentinel.bin
disk-engine/target/debug/sysctrl-disk-engine.exe verify-job APPROVED_JOB_JSON TRUST_JSON
```

See `docs/disk-release-readiness.json` for publication blockers. Locally generated recovery media, Microsoft/QEMU binaries, VM images and evidence stay in ignored `.tools`; they are not redistributed in the repository or public downloads.
