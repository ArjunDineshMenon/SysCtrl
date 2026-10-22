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
| Windows Disk Management shortcut | Explicit button launches only system-directory `mmc.exe` with the fixed `diskmgmt.msc`; administrator and mutation guards; clears current review | UI build/native compilation passed; three existing draft/review cases passed, one after a cold-load retry | Actual console launch pending the installed desktop | Not launched on the host; no partition command is submitted |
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

### Native 4096-byte-sector result (2026-10-22)

The closed `.tools/storage-4k-run-v4` fixture completed all six real NTFS operations on its 8 GiB NVMe virtual disk: 512→256 MiB shrink, overlapping right move, overlapping left move, relocation left, growth to 512 MiB, and creation/format of a 128 MiB partition. The reported NTFS minimum was 231,649,280 bytes. Independent evidence in `.tools/storage-4k-collected-v4` verifies reciprocal GPT checksums, preserved partition GUID, both NTFS boot records, redundant job journals, signed approval and the extracted sentinel SHA256. Guest ACL and alternate-stream comparisons passed. Windows boot, VM interruption and physical hardware remain unverified by this fixture.

The installed 7-Zip 26.04 rejected both this 4K GPT image and its standalone NTFS partition. The collector now validates geometry first, extracts only the original partition's verified byte range, and optionally uses the independent read-only [Dissect NTFS parser](https://docs.dissect.tools/en/latest/projects/dissect.ntfs/index.html) for the sentinel. The pinned parser dependencies are development evidence tools, not part of the desktop app or recovery worker. Windows PowerShell output is explicitly UTF-8 so subsequent Python readers receive valid JSON. Geometry-only preflight never claims file-hash or VM-cut verification; final verification still requires the independently extracted sentinel.

```text
python -m pip install --target .tools/ntfs-reader -r tests/recovery/requirements-evidence.txt
powershell -File scripts/collect-storage-lab.ps1 -Run .tools/storage-4k-run-v4 -Output FRESH_EVIDENCE -Python PYTHON_EXE -NtfsReaderPath .tools/ntfs-reader
```

Twenty-two local Python tests passed, including exact byte-range extraction for 512/4096-byte NTFS, refusal of unverified identities/ranges and preservation of existing evidence. The prior 512-byte worker-interruption evidence still passes the strengthened verifier. CI run `39644553319` at `5cc735c` passed browser, macOS, Ubuntu and Windows checks, including Windows' disposable-VHD integration test. No safety check was disabled and no public release was made.

### Opt-in automated installed-Windows fixture

The `deploy-automated` media variant stages a separate audit answer file and a QEMU-only audit hook in a fresh evaluation deployment. The ordinary `deploy` mode remains manual. The automated hook requires the explicit disposable-fixture flag, administrator access and exactly one hash-checked local tools CD. Native preparation independently checks the labelled 64/8 GiB disks, signs the fixed batch and preserves its boot/journal safeguards. This hook is never installed by the desktop app.

The development controller's `schedule-deferred` command performs the same approved scheduling as `schedule` but lets Windows audit setup request the restart. The audit command returns 2 only after preparation/scheduling succeed, causing the same command to run again after recovery; it then runs the existing native completion and file/ACL/stream verifier and returns 0. Errors return 3, stopping the audit pass without reporting a successful reboot. These are Microsoft's documented [WillReboot=OnRequest return codes](https://learn.microsoft.com/en-us/windows-hardware/customize/desktop/unattend/microsoft-windows-deployment-runsynchronous-runsynchronouscommand-willreboot). No setup-completion registry bypass is used.

Three audit configuration/refusal tests passed, PowerShell syntax checks passed, and the all-feature Rust suite (45 tests), Clippy and static binary build passed. Both new local media builds completed WIM integrity verification. The media builder now captures wimlib's informational stderr separately and checks its exit code; an informational blank stderr line no longer triggers Windows PowerShell's `NativeCommandError`. The automatic audit/recovery round trip is not yet verified. `.tools/windows-auto-deployment-v1` is the new disposable deployment; after it stops, first boot must use the fresh `.tools/windows-lab-tools-v2/windows-lab-tools.iso`.

The earlier `windows-first-boot-v5` setup failed after interruption, before a usable installed desktop. Its 13 Panther files were copied to the untouched guest journal and independently extracted into `.tools/windows-failed-setup-evidence-v5` after a guest-requested shutdown. The accelerated `windows-first-boot-v6` experiment did not reach a usable desktop during observation; its diagnostics and overlays are preserved. TCG remains the active development path, and no host virtualization setting was changed.

### Recovery confirmation and browser CI

CI run `39709037184` exposed a confirmation race: preparation briefly rendered the old checked backup acknowledgement under the new prepared review, then a passive effect cleared it after the next interaction. Approval inputs now reset synchronously when review identity/expiry changes, preserving the mounted durable job state. The browser helper explicitly checks that the prepared review starts unacknowledged. Exact text, expiry and fresh backup acknowledgement remain required.

Nineteen repeated recovery cases passed under the development server; the first case timed out during cold page loading before reaching recovery. Browser acceptance now builds and serves the production bundle on an isolated strict port, avoiding development transforms inside the first test and accidental reuse of an existing developer server. All 36 browser cases then passed, including confirmation, expiry, cancellation, scheduling/preparation failures, drafts and accessibility. The production UI build passed. These tests mock native IPC and do not validate Windows disk writes.

### Recorded VM cut and baseline serialization correction

On 2026-10-22, the `.tools/storage-vm-powercut-run-v1` guest reached its flushed `READY_FOR_VM_POWER_CUT` marker during the first overlapping move. The guarded host harness retained a screenshot, verified QMP/block/thread ownership and abruptly terminated QEMU PID 10908 at `02:19:01Z`. The same unchanged images/UEFI state and pinned ISO passed closed-image preflight and restarted as PID 7552 at `02:19:13Z`. This establishes an actual VM termination/restart, not completed engine resumption or a passing final file check.

During that run, an independent Windows PowerShell check found that older fixture baselines serialized `Get-Content`'s extended string as a JSON object containing `value` and provider metadata. After a VM restart, comparing that object to an actual alternate-stream string always fails. New baselines explicitly store plain string content; a pure decoder also reads the legacy string-valued `value` property and refuses malformed values. A regression test reproduces the real Windows PowerShell JSON round trip without executing the storage fixture. The baseline file is not rewritten and content comparisons remain exact. The already booted v1 ISO is unchanged; its final result must be retained and assessed separately from a fresh corrected-media rerun. No completed VM-cut claim is made yet.

All 26 Python checks passed after the baseline correction, and corrected `storage-vm-powercut-media-v2` passed local WIM integrity verification. It has not yet completed a fresh VM test.

### External CI account block

GitHub run `39711274375` at `4e21c73` refused to start all four jobs, with empty step lists and this annotation: "The job was not started because recent account payments have failed or your spending limit needs to be increased." This is separate from the browser confirmation defect fixed locally. Account billing/spending settings were not changed; the latest revision cannot be described as CI-passing until hosted jobs can run again.

Desktop checks now run once for each feature PR update, rather than on both its push and PR events; `main` pushes remain checked. Per-PR/ref concurrency cancels superseded runs. No validation job was removed, and the private repository remains private. These changes reduce duplicate future usage but cannot resolve GitHub's account billing restriction.

### One-shot deployment handoff

`scripts/queue-installed-windows-lab.ps1` can wait for an owned evaluation deployment to stop and invoke the existing closed-image first-boot launcher once. It binds the deployment VM/process identity and tools ISO hash, refuses existing output/duplicate queues and persists its waiting/failed/started state. It never kills a VM, retries an installation or repairs an image. A four-hour wait limit stops only the coordinator. The first-boot launcher still independently requires a genuine deployment-complete marker, closed regular-file backing chains, a fresh output and resource headroom before creating overlays.

The rejection test for absent licence acceptance, an unrelated live PID and existing output passed. A read-only preflight passed against `.tools/windows-auto-deployment-v1` and `.tools/windows-lab-tools-v2/windows-lab-tools.iso`; the queued destination is `.tools/windows-auto-first-boot-v1`. The handoff's actual execution and subsequent Windows recovery round trip remain unverified. Inspect the source's `first-boot-queue.json` and `first-boot-launch.log` before attempting another handoff.

All 27 Python checks passed. After a background coordinator could not resolve `Get-FileHash`, its process now pins Windows PowerShell's system module directory; no machine/user environment setting changes. Full Windows PowerShell 5.1 preflight and refusal tests passed. Coordinator PID 3560 then persisted `waiting_for_deployment` at `02:39:28Z` with the expected source and ISO hash. The interrupted data fixture has independently reached resumed, verified copying beyond its original 16 MiB checkpoint; the six-operation completion and corrected-media rerun remain outstanding.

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

Deployment subsequently completed and shut down. Its exact guest-written completion marker and transcript were extracted from the exclusively opened closed journal disk. Fresh first-boot overlays are now running in `.tools/windows-first-boot-v1`, with a data-only local tools CD, no network, shares or host devices. QEMU zero-write detection is enabled for these overlays to avoid materializing every unused sector during a whole-volume move; guest readback verification and flush behavior remain enabled. The baseline Windows image is preserved. Windows desktop startup and the full recovery round trip remain unverified.

Existing-job status, cancellation, completion and execution now use `load_existing`, which refuses an empty checkpoint instead of creating new prepared state. Explicit initial preparation remains the only initializer. Six executor cases pass, including a byte-for-byte empty-journal non-mutation check, and the native app compiles against this change.

The optional `recovery-lab` controller generates a fixed Windows/WinRE test plan from actual raw GPT identities and current NTFS limits, prepares the same WIM-bound worker, reserves scratch, schedules only an exact unexpired digest, and verifies observed GPT/NTFS/boot state after Windows starts. It supports cancellation before writes and is excluded from normal builds. The proposed fixture shrinks Windows 40→39 GiB, moves WinRE right 256 MiB, moves Windows left 256 MiB, grows Windows to 40.5 GiB and creates a 128 MiB data partition. EFI/MSR stay fixed. This controller compiles; its actual round trip has not yet passed. The local tools script separately compares a sentinel, Windows DLL/loader hashes, ACL and alternate stream, and explicitly does not claim app-UI or physical validation. Its CD is built and attached to the first-boot VM.

The QMP helper now supports bounded literal ASCII and explicit keyboard chords only after matching the recorded VM name. Enter remains a separate action; multiline/non-ASCII/oversized input is rejected before sending keys. Three encoding tests and read-only status/screenshot checks pass. No host keyboard or desktop automation is used. New fixture CLI argument-boundary tests pass before context or file creation. One browser case initially timed out waiting for its cold Storage import; it passed on retry (29.6 seconds), while the other two targeted review/scheduling cases passed immediately. Browser commands are still mocked.

`verify-job APPROVED_JOB TRUST` provides read-only signature verification and explicitly reports `scheduled: false`. A targeted executable test passes for a valid approval, checks that it creates no scheduling files, and rejects tampered or malformed input. `collect-storage-lab.ps1` refuses a live recorded process, requires exclusive image access, creates fresh conversion/evidence outputs, verifies the approval and independently checks GPT/NTFS/journals/file content. It passed on both the original and interruption fixtures. The checker also binds both journal slots to the extracted trust digest and checks the protective MBR; it does not treat signature validation as scheduling permission.

Tuning navigation and new-write endpoints are removed. Reviewed restoration of previously applied CPU/GPU settings remains available; no restoration runs automatically. OS migration and Linux/macOS disk writes remain outside this release.

## Reproduce

### Resuming the existing Windows fixture

`scripts/resume-installed-windows-lab.ps1 -Directory .tools/windows-first-boot-v1 -ValidateOnly` checks a closed, previously authorized evaluation VM without creating files or launching QEMU. Omit `-ValidateOnly` to resume the existing overlays with their UEFI state. It refuses live processes, changed image locations, reparse paths, wrong sizes/backing chains, corrupt/dirty images and occupied QMP ports. Network, host devices and shared folders remain absent. Original VM records and new stdout/stderr logs are retained per resume; the current record is atomically replaced, and a recording failure stops only the QEMU process that invocation created.

On 2026-10-21, seven automated refusal cases and three QMP encoding cases passed. A read-only preflight of the closed existing fixture passed; the fixture was then resumed and rejecting a second live resume was verified. This restores test progress after the host stopped; it does not establish recovery execution or Windows bootability. The previous matrix's stale data-partition validation rows have been corrected to match the recorded 512-byte NTFS results above.

The resumed first-boot image subsequently reported an interrupted Windows Setup. Its Panther logs were copied to the untouched guest journal, then extracted after the guest stopped into `.tools/windows-failed-setup-evidence-v1`. They show initial setup/package registration on October 14 without a completion record. The failed overlays are retained. Fresh overlays from the closed original deployment are now completing setup; no setup-completion registry bypass was applied.

The installed-Windows launcher now records its CPU and optional accelerator. TCG remains the default, using the same Nehalem model as the existing WinPE fixture; old records retain their original `max` model when resumed. Exploratory WHPX modes did not reach a usable Windows desktop during observation. A firmware-only probe reached the UEFI shell with the userspace interrupt controller; that is not Windows validation. QMP diagnostics retain only fixed read-only status, CPU, block and register queries. No host virtualization/security setting was changed. [QEMU's WHPX reference](https://www.qemu.org/docs/master/system/whpx.html) describes the backend and its diagnostic interrupt-controller option.

The first booted 4096-byte-sector NVMe fixture stopped before initialization because StorNVMe reports the controller serial with four padding spaces and namespace suffix: `SYSCTRL_LAB_DATA    _00000001.`. The fixture accepts exactly that observed namespace-1 form on 4096-byte media, as well as the original controller form. It still checks QEMU/recovery context, size, sector size, blank boundaries and signed identities; prefix matches or other namespace IDs are refused. Targeted guard tests and static worker compilation passed; the fresh real-NTFS rerun is pending. This is a fixture identity correction, not general physical-write enablement.

### VM power-interruption fixture (implementation; execution pending)

The `storage-vm-power-cut` media mode runs the existing abrupt-worker-exit injection, flushes a job-bound checkpoint marker and pauses at `READY_FOR_VM_POWER_CUT`. `cut-storage-lab-power.ps1` checks the owned QEMU executable, exact QMP VM identity, block-file whitelist and CPU-thread process ownership before abruptly terminating that process. It retains a screenshot and separate requested/completed host records. It refuses unrelated live processes. This specific fault boundary is after 16 MiB of verified copying and worker exit; it does not simulate a cut in the middle of a filesystem service call or an unflushed destination write.

`resume-storage-lab.ps1` restarts only those same closed regular-file images and the pinned ISO, without creating a disk. In the guest, the power-cut mode recognizes an existing GPT fixture only with the job-bound marker and existing signed job/checkpoints; it never initializes or pre-mounts the unfinished target. The native worker revalidates the approval and resumes. A restart marker alone is insufficient for a passing report: `collect-storage-lab.ps1 -RequireVmPowerCut` also verifies the independent host cut/resume records, screenshot, journal generations, final GPT/NTFS geometry, file hash, ACL and stream evidence. Existing worker-only evidence still verifies as worker-only and is explicitly rejected as proof of VM power interruption.

Eighteen local Python guard/encoding checks and PowerShell syntax checks passed. The disk-engine suite passed 45 tests with all features and Clippy passed. Actual VM power-cut execution, Windows-volume movement, app UI acceptance and physical validation remain outstanding. The macOS test fixtures now resolve the temporary directory's physical Unix parent before creating images; production symlink refusal remains unchanged.

```text
powershell -File scripts/build-serviced-probe-media.ps1 -ServicedWim SERVICED_WIM -Output FRESH_MEDIA -Mode storage-vm-power-cut
powershell -File scripts/start-recovery-lab.ps1 -Iso MEDIA_ISO -Output FRESH_RUN -ExistingDisk CLOSED_4GIB_TOOLS_BASE -StorageLab -QmpPort 4458
python scripts/lab-qmp.py RUN screenshot
# Visually verify READY_FOR_VM_POWER_CUT before the deliberate disposable-VM cut.
powershell -File scripts/cut-storage-lab-power.ps1 -Directory RUN -Python PYTHON_EXE -ObservedCheckpoint READY_FOR_VM_POWER_CUT
powershell -File scripts/resume-storage-lab.ps1 -Directory RUN -ValidateOnly
powershell -File scripts/resume-storage-lab.ps1 -Directory RUN
# Collect only after the resumed guest completes and stops.
powershell -File scripts/collect-storage-lab.ps1 -Run RUN -Output FRESH_EVIDENCE -Python PYTHON_EXE -RequireVmPowerCut
```

CI fixes also retain the original checks: Rust formatting was corrected; the legacy memory-offset restoration variant is compiled only for its supported backends/tests; and image tests use physical temporary paths on macOS. CI now includes the optional recovery-lab features and harmless Windows launcher refusal tests. No failing safety test was disabled. Run `39644553319` at `5cc735c` passed all four jobs; subsequent evidence-collector changes require their own CI run.

```text
python -m unittest discover -s tests -p test_windows_lab_resume.py -v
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
