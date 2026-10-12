# Windows disk management

## Unreleased custom backend

The development build adds a separate saved batch planner and a standalone disk-image relocation worker. See [implementation and validation](DISK-ENGINE-VALIDATION.md) and [worker commands](../disk-engine/README.md). Physical batch application, recovery scheduling and NTFS relocation remain unavailable. The table below describes the existing online tools, not an offline relocation implementation.

## Scope of 0.6

The Windows basic-disk implementation uses the Windows Storage provider. It preserves the existing review, exact confirmation, two-minute expiry, stable identities, fresh geometry checks, and global mutation lock. Closing and navigation are blocked during an applied operation. No retry or rollback is automatic.

| User goal | Current implementation | Limits |
| --- | --- | --- |
| Create a partition | Create and format in verified aligned unallocated space | NTFS/exFAT; creation on Windows boot disks requires GPT; formatting failure may leave a new partition |
| Shrink or grow a partition | NTFS resize within freshly queried Windows bounds | No partition moving; unmovable files may restrict shrinking |
| Expand Windows | Check the selected Windows volume and prepare its maximum supported size | Requires usable adjacent space on the right; no instant expansion through another partition |
| Rename a drive | Set its filesystem label and read it back | Eligible NTFS/exFAT volumes; no formatting |
| Optimize a drive | Windows selects maintenance for the medium | Supported NTFS volumes; unsupported media may need no action |
| Check filesystem errors | Online NTFS scan | Can record corruption in NTFS metadata; no repair, offline action or reboot |
| Move/merge nonadjacent partitions | Unavailable | Requires a separately tested offline engine |
| Migrate Windows to SSD | Unavailable | Requires a boot-aware copy engine and recovery environment |

EFI, recovery and reserved partitions remain protected. Encrypted or unknown-encryption volumes and dynamic, clustered, offline, read-only, unhealthy and Storage Spaces layouts are refused. Running Windows can be resized, renamed or maintained only when its other eligibility checks pass. Volume data and backups are still the owner's responsibility: no partition utility can guarantee zero data loss under power loss or hardware failure.

The size assessment is read-only and queried on demand. Its maximum is bounded by both the Windows provider and the next partition/disk boundary. It distinguishes free bytes inside a filesystem from unallocated extents. Selecting its recommended size only changes the form; a new preview and confirmation are still required. Selection changes and refreshes discard prior results.

## Interactive partition editor

Selecting a partition opens a modal editor. It queries the native Windows resize limits, then enables draggable edges, a whole-MiB size slider, and a numeric size field. The preview shows partition size and unallocated space before and after it. Arrow keys change an edge by 1 MiB; Shift changes it by 1 GiB. Cancel/Escape discards the proposal and returns focus to the selected segment. Background controls remain inaccessible until the popup closes.

Right-edge NTFS resizing is executable through the existing backend. The popup prepares an immutable review; it does not bypass typed confirmation, expiry, fresh disk checks, or protected-volume validation. After a successful shrink, Windows inventory supplies the new unallocated extent. Selecting it opens the creation popup with name, size, free drive letter and NTFS/exFAT selection. The default letter avoids letters already reported on all physical disks. Creation remains a separately reviewed operation; a shrink is not rolled back if later creation fails.

Unallocated space also offers an extension route. An adjacent right-hand gap queries fresh Windows limits before reviewing an extension. The suggestion is capped by the provider, not merely the gap's apparent size. Unsupported or changed assessments do not authorize a write.

**Left-edge resizing and moving are explicitly non-executable recovery previews.** The UI displays them to explain the geometry, with Review disabled whenever the starting offset changes. No recovery job, reboot or relocation is submitted. The existing native request validator continues refusing offsets for resize operations.

For a nonadjacent gap, the layout explanation shifts each intervening partition into the gap, beginning nearest the gap. Moving a gap left means shifting these partitions right; moving it right means shifting them left. The target may then extend into the resulting adjacent gap. Left-side extension additionally relocates the target itself. Protected intervening partitions remain visible in the explanation and are never proposed for deletion. Ambiguous identities, overlaps, out-of-disk geometry and routes with additional intervening gaps are rejected rather than described as a simple move. This planner is geometry only, not an executable authorization.

Research references: [MiniTool Move/Resize](https://www.partitionwizard.com/help/resize-partition.html) describes edge dragging, moving the whole block, numeric sizes and reviewing before Apply. [AOMEI Resize Partition](https://www.diskpart.com/help/resize-partition.html) distinguishes adjacent space from moves, supports either edge in its own engine, and describes recovery-mode cases. [AOMEI Move Partition](https://www.diskpart.com/help/move-partition.html) describes moving intervening partitions to bring space next to the target. These products use their own relocation engines; Windows Storage `Resize-Partition` cannot supply that behavior by changing a partition's size alone.

Acceptance for the editor includes mouse dragging, keyboard edges, cancellation and focus restoration, narrow windows, stale asynchronous responses, exact create/resize requests, and protected nonadjacent route explanations. Geometry tests include overlapping move proposals and reverse ordering from a left-hand gap. These tests do not validate data copying or recoverability because that engine remains unimplemented.

## Next milestone: offline engine

The owner has confirmed support for reboot into a recovery environment when the running Windows volume must move or be copied. The current app contains no boot-scheduling, migration or raw-sector-writing command. Implement those operations as a separate milestone rather than hiding them behind existing resize controls.

1. **Read-only planning:** inventory stable source/target identities, logical/physical sector sizes, GPT layout, firmware mode, filesystem state, encryption and boot dependencies. Explain intervening partitions. Initially restrict migration to a healthy basic GPT Windows installation, a distinct empty SSD, compatible sector sizes and sufficient capacity. A smaller SSD needs filesystem-aware copying and validated size calculations; used bytes alone are insufficient.
2. **Recovery session:** create and validate bootable recovery media; bind the approved plan to disk identities, layout hashes, expiry and explicit source/destination confirmation. Re-inventory after boot. Refuse a target that became a source/system disk or acquired data. Keep secrets and payment sessions out of recovery media.
3. **Partition relocation:** implement filesystem-aware, exclusive offline access and verified copy/checkpoint handling. Overlapping moves require recoverable staging and a verified backup before overwriting source blocks. A progress bar or partition-table edit is not a relocation engine. Do not remove EFI/Recovery partitions as an expansion shortcut.
4. **Windows migration:** copy all required EFI/MSR/Windows/Recovery content, create destination-specific identities, rebuild boot configuration, and configure Windows Recovery on the destination. Validate files and boot metadata before offering cutover. Leave the source untouched and independently bootable. Treat encryption, recovery keys and OEM layouts as explicit compatibility cases.
5. **Recovery and acceptance:** inject power/process failures at every copy and metadata boundary on disposable virtual disks. Test resume, damaged media, insufficient scratch space, changed identities, 512e/4Kn compatibility, UEFI boot, WinRE, source/destination swap, a larger SSD and a smaller supported SSD. Boot the migrated Windows installation in a VM, then validate on physical hardware. No public migration control or paid claim before these pass.

Split/merge, alignment, partition-table conversions, disk cloning, secure erase and recovery each need their own filesystem/layout compatibility policy and acceptance tests. They are not implied by the online operations above.

## Validation

Rust tests cover right/left/distant free space, recovery blockers, provider bounds, malformed geometry, ambiguous identities, encryption, labels, boot protection, expiry and concurrent changes. Browser tests cover non-writing size suggestions, discarded stale results, map selection, maintenance requests, renaming and exact confirmation. The elevated Windows CI test creates its own 512 MiB VHDX, checks a marker file after resize assessment, rename, scan and optimization requests, then exercises the existing create/resize/letter/format/delete paths. It checks that host disk layouts do not change and detaches its fixture. Never substitute a physical user disk for this fixture.

Windows behavior references: [basic-volume extension](https://learn.microsoft.com/windows-server/storage/disk-management/extend-a-basic-volume), [Optimize-Volume](https://learn.microsoft.com/powershell/module/storage/optimize-volume), [Repair-Volume](https://learn.microsoft.com/powershell/module/storage/repair-volume), [Windows system and recovery partition capture/apply](https://learn.microsoft.com/windows-hardware/manufacture/desktop/capture-and-apply-windows-system-and-recovery-partitions).
