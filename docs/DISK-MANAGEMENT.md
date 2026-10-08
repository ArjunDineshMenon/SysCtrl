# Windows disk management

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
