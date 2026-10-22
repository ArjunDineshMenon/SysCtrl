# Recovery feature matrix

Development branch: `sysctrl/custom-disk-backend`. No candidate installer or website download has been published. This matrix distinguishes executable implementation from validation; it is not a production support promise.

| Capability | Implemented code | Validation completed | Release status |
|---|---|---|---|
| Directional overlapping moves, chunk manifests, source scratch | Rust file/device provider | Generated image copying and interruption tests | Image tool only |
| GPT relocation/creation and NTFS boot-record changes | Native transaction engine | Generated images and six-operation real NTFS data-disk batches on 512/4096-byte sectors; independent GPT/boot-record checks | Windows-volume relocation remains unverified |
| Authenticated approvals and approved write ranges | Ed25519, WIM-bound trust, GUID/geometry checks | Malformed, tampered, overflow and overlap tests | QEMU-only writes |
| Durable sequential job state and per-operation results | Native recovery executor | Mock interruption, rejection, cancellation and failed boot verification | Full OS sequence unverified |
| Immutable plan IDs, digest, expiry and exact confirmation | Registry and desktop IPC | Approval tests and browser workflow tests | Physical scheduling blocked |
| NTFS shrink/grow and new-volume format | Fixed Windows Storage adapter | Real 512→256→512 MiB data-volume resize, overlapping left/right moves and 128 MiB NTFS creation on 512/4096-byte sectors; file/ACL/stream checks passed | Wider filesystem/interruption matrix pending |
| NTFS dirty flag, encryption and hibernation refusal | Native flag query and fixed read-only inspection | Real WinPE healthy unencrypted NTFS/dirty-flag query passed; refusal tests remain incomplete | Fail closed on unknown state |
| Local recovery image preparation | ADK component extraction and isolated WinPE servicing | Serviced WIM integrity, boot and required runtime probes passed in QEMU | Installed-Windows recovery round trip pending |
| Persistent boot default, restoration and retirement | Fixed BCD adapter, signed per-job image preparation | Compiles; installed-Windows VM test pending | Not production enabled |
| Restart execution and post-Windows completion report | Desktop IPC, native worker, final GPT/NTFS readback | Mocked UI flow; complete bootable Windows flow pending | Not production enabled |
| Same-target-disk journal volume | Planned raw checkpoint container/provider | Not implemented | Explicit blocker for these layouts |
| Separate untouched internal journal disk / optional USB | Signed storage coordinates and preallocated scratch | Data-disk fixture and abrupt worker-exit resumption passed on a separate virtual disk | Full Windows recovery flow pending |
| Resume a closed installed-Windows test VM | Owned image/chain checks and fixed isolated QEMU launcher | Read-only preflight, refusal cases and actual existing-overlay restart passed | Development harness only |
| Automatic native Windows recovery acceptance | One-shot closed-deployment handoff, opt-in audit hook, deferred approved scheduling and post-recovery verification | Configuration/refusal tests, read-only queue preflight, static compilation and local media integrity passed | Actual installed-Windows round trip pending; app startup auto-apply remains off |
| VM power-cut/resume test harness | Durable guest marker, guarded host termination, exact-image restart and independent evidence verification | Actual guarded VM termination and exact-image restart performed; refusal/encoding tests passed | Final resumed-engine/file verification pending; baseline serialization correction requires a fresh rerun |
| Storage-driver/Secure Boot/physical interruption behavior | Validation harness preparation | No dedicated physical tests | Release blocked |

The laptop's physical disks and boot configuration remain read-only. Local VM writes are confined to labelled regular-file virtual disks. The earlier missing `WINDIR` child-environment issue was corrected before the passed data-disk fixture. An abrupt worker exit is not a VM power-interruption test. Passing image, data-partition or UI tests does not validate movement of the running Windows installation.

Paid activation remains unavailable. Website claims and downloads must be updated only after the installer, VM and physical release gates pass. Recovery evidence is retained; supported resumption is forward recovery, not automatic rollback of a partially completed batch.
