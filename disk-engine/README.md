# SysCtrl recovery engine

Experimental native Rust worker with no desktop WebView dependency. Its file provider operates on regular local image files. Its Windows device provider permits raw writes only in QEMU WinPE with a signed, WIM-bound job, matching persistent identities, an offline target and approved write ranges. Public physical writes remain disabled.

Build and test with Rust 1.89 or newer:

```powershell
cargo test --manifest-path disk-engine/Cargo.toml
cargo build --release --manifest-path disk-engine/Cargo.toml
```

The console binary has no Tauri/WebView dependency:

```text
sysctrl-disk-engine inspect-image disk.img 512
sysctrl-disk-engine plan-image-move disk.img 512 PARTITION-GUID TARGET-LBA empty-job-directory
sysctrl-disk-engine apply-image-job disk.img job-directory CONFIRM-IMAGE-WRITE
```

The job directory must already exist and be empty when planning. The target is a sector number, not a byte offset. Applying changes the image file. Preserve the plan, manifest, journals and scratch until verification completes. Repeating apply resumes only when observed bytes and checksummed evidence prove the checkpoint.

## Implemented

- Direction-aware overlap copying, durable source/old-destination scratch, checksummed double-slot journal, flushed writes and readback.
- Identity and full-image digest binding, exclusive file access and rejection of symlinks, reparse points and hard links.
- Strict primary/backup GPT CRC and geometry checks; canonical protective MBR, version 1 headers and 128-byte entries.
- Microsoft basic-data and recovery partition moves inside an image, preserving GUID, type, attributes and name. EFI/MSR remain protected.
- Primary and backup NTFS boot-sector hidden-sector fields updated after copying, with GPT backup committed before primary.
- Resume from interrupted copy and metadata checkpoints; unproven state is refused.

## Limits

The Windows worker also contains fixed JSON Storage/BCD adapters, NTFS supported-size queries, resize and owned-partition formatting, GPT creation/relocation, boot preparation and a sequential recovery executor. `run-recovery` loads trust from the prepared WIM rather than an arbitrary submitted public key. A prepared image is insufficient: the persisted job must have been explicitly scheduled. The desktop scheduling interface accepts an immutable reviewed plan ID and exact confirmation, never a replacement draft.

Copying uses directional chunks, an immutable checksum manifest, two scratch banks, redundant checksummed journals and flushed destination readback. Full checkpoint verification runs at start/resume and completion, rather than once per chunk. Verified byte progress follows a durable chunk commit. GPT metadata commits preserve identities/attributes and update primary/backup NTFS hidden-sector fields. Generated GPT transaction tests cover 512/4096-byte sectors. Synthetic NTFS boot records do not establish real filesystem health, bootability or physical power-loss durability.

Locally acquired Microsoft components can be prepared and probed using the scripts in `scripts/` and `tests/recovery/`. The launcher uses TCG, UEFI, 4 GiB RAM, regular-file virtual disks, no network or host drive passthrough, and a named localhost QMP endpoint. Microsoft media remains an ignored local dependency; it is not redistributed with this repository.

Current Windows execution requires recovery/journal storage on a separate untouched internal disk or optional USB. Same-target-disk raw checkpoint storage is unfinished. USB is not universally mandatory. EFI/MSR are protected; only same-disk movement of supported healthy, unencrypted NTFS partitions is in scope. OS migration, Linux/macOS disk writes and whole-batch rollback are absent.

Compilation and image/mock tests do not establish real NTFS, boot or power-loss safety. The complete Windows reboot workflow and dedicated physical validation remain release gates. See [validation status](../docs/DISK-ENGINE-VALIDATION.md) and [feature matrix](../docs/DISK-RECOVERY-FEATURE-MATRIX.md).
