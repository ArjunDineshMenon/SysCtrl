# Recovery feature matrix

Development branch: `sysctrl/custom-disk-backend`. No candidate installer or website download has been published. This matrix distinguishes executable implementation from validation; it is not a production support promise.

| Capability | Implemented code | Validation completed | Release status |
|---|---|---|---|
| Directional overlapping moves, chunk manifests, source scratch | Rust file/device provider | Generated image copying and interruption tests | Image tool only |
| GPT relocation/creation and NTFS boot-record changes | Native transaction engine | Generated 512/4096-byte-sector fixtures; torn metadata recovery | Real NTFS relocation not yet verified |
| Authenticated approvals and approved write ranges | Ed25519, WIM-bound trust, GUID/geometry checks | Malformed, tampered, overflow and overlap tests | QEMU-only writes |
| Durable sequential job state and per-operation results | Native recovery executor | Mock interruption, rejection, cancellation and failed boot verification | Full OS sequence unverified |
| Immutable plan IDs, digest, expiry and exact confirmation | Registry and desktop IPC | Approval tests and browser workflow tests | Physical scheduling blocked |
| NTFS shrink/grow and new-volume format | Fixed Windows Storage adapter | Compiles; real WinPE API probes in progress | Not advertised as validated |
| NTFS dirty flag, encryption and hibernation refusal | Native flag query and fixed read-only inspection | Compiles; disposable guest probes in progress | Fail closed on unknown state |
| Local recovery image preparation | ADK component extraction and isolated WinPE servicing | A VM produced the serviced WIM, ISO and completion marker; WIM integrity verified | Recovery runtime probes in progress |
| Persistent boot default, restoration and retirement | Fixed BCD adapter, signed per-job image preparation | Compiles; installed-Windows VM test pending | Not production enabled |
| Restart execution and post-Windows completion report | Desktop IPC, native worker, final GPT/NTFS readback | Mocked UI flow; complete bootable Windows flow pending | Not production enabled |
| Same-target-disk journal volume | Planned raw checkpoint container/provider | Not implemented | Explicit blocker for these layouts |
| Separate untouched internal journal disk / optional USB | Signed storage coordinates and preallocated scratch | Compiles; full execution proof pending | Required for current VM milestone |
| Storage-driver/Secure Boot/physical interruption behavior | Validation harness preparation | No dedicated physical tests | Release blocked |

The laptop's physical disks and boot configuration remain read-only. Local VM writes are confined to labelled regular-file virtual disks. The first probe exposed a missing `WINDIR` variable in the worker's sanitized child environment; its corrective rebuild is being tested. Passing image or UI tests does not close this runtime-validation requirement.

Paid activation remains unavailable. Website claims and downloads must be updated only after the installer, VM and physical release gates pass. Recovery evidence is retained; supported resumption is forward recovery, not automatic rollback of a partially completed batch.
