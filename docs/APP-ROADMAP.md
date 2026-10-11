# SysCtrl product roadmap

SysCtrl is a minimal PC companion with a free, account-free monitoring core and optional donations. Windows is the primary commercial target. Linux monitoring remains available and macOS is experimental. The public beta is a meaningful first release, not feature parity with every hardware and partition utility.

## Version 0.5.0 beta

- Home: CPU, memory, graphics, and network summaries; expandable per-core CPU, cooling, and hardware details; selection for multiple GPUs.
- Activity: apps, session history, and alerts in focused tabs. Search/sort, exported CSV, sustained local alert thresholds, and clear sampling gaps.
- Storage: mounted volume capacity and activity plus a native-selected, read-only folder space analyzer with progress, stop, largest files/folders, and explicit partial results.
- Tuning Pro preview: supported NVIDIA power/clocks on Windows and Linux; compatible Windows AMD ADLX voltage targets/offsets and maximum core frequency; five local draft profiles and sliders. Native privilege, driver bounds/steps, component terms, confirmation and readback are enforced. CPU tuning, NVIDIA voltage curves and fan writes remain unavailable.
- Disk management: Windows basic-disk maps, NTFS resize, partition creation, data format/delete, and drive-letter changes with immutable, expiring previews and exact confirmation. Protected/encrypted/unsupported layouts are refused. No partition moving, cloning, or recovery yet.
- Support: first-party support/release links and the owner's verified donation QR, revealed on demand. The exact original payment payload is checked at full and display resolutions.
- Settings: themes, optional startup/tray behavior, diagnostics review, optional loopback metrics. Monitoring stays local.

Separate collector workers isolate slow drivers. Polling slows when hidden/minimized; battery probes run independently. Charts only render active sections and histories/logs/scan results stay bounded. Lightweight targets are median idle CPU below 1%, total process-tree memory below 200 MB, and usable startup below 3 seconds on a published reference machine. These are targets until measured, not current marketing claims.

## Version 0.6.0 beta - Windows storage foundation

- On-demand NTFS resize assessment with aligned current Windows limits, adjacent-space checks, and explanations for intervening partitions and left/distant gaps.
- Selectable disk-map partitions and unallocated ranges; free space inside volumes shown separately.
- Rename NTFS/exFAT volumes without formatting, with native label readback.
- Media-aware Windows optimization and scan-only online NTFS checking. Neither changes partition geometry; scanning never schedules repair or a reboot.
- Existing identity guards, exact typed confirmation, expiry, revalidation and mutation locks apply to all new operations.

Nonadjacent moves, merging volumes and bootable OS migration remain unimplemented. The offline design and acceptance cases are in [DISK-MANAGEMENT.md](DISK-MANAGEMENT.md).

## Stable monitoring release

Complete [RELEASE-GATES.md](RELEASE-GATES.md): Windows/Linux/macOS physical hardware and clean install matrices, sleep/hotplug/error cases, accessibility, notification delivery, 24-hour soak, and published resource measurements. Sign Windows installers; sign/notarize macOS bundles. Configure and test signed updates. Add native Intel/AMD Windows and macOS hardware providers with a documented compatibility table.

Next useful free additions include notification test/mute, supported startup-app inspection, localization, long-session recording with explicit retention, and better hardware metadata where the OS exposes it. Keep common actions readable and put advanced details behind expansion.

## Tuning Pro

The current development candidate adds separate Processor, Graphics and Profiles sections, Windows AC/DC CPU frequency-policy limits with original-policy restoration, visible reasons for disabled controls, and removal of GPU memory-offset drafts/new requests. CPU voltage and overclocking are blocked by missing licensed vendor integrations. GPU clock/voltage writes are gated until dedicated physical validation exists. This candidate is not yet published. See [TUNING-VALIDATION.md](TUNING-VALIDATION.md) for vendor evidence, the hardware matrix and release requirements.

Overclocking, undervolting, and fan profiles require separate vendor/platform adapters and an authenticated, narrowly scoped privileged helper. Detect capabilities per device. Validate limits, read back every change, restore known settings on timeout/crash, and leave startup auto-apply disabled by default. Test recovery and driver changes on physical hardware before charging for supported controls. Sell guided profiles, convenience, and support only after that evidence exists.

## Storage Pro

The Windows beta has stable disk identities, one expiring operation preview, and supported create/delete/format/drive-letter and NTFS shrink/extend operations. Next are move/split/merge/align/clone, and carefully scoped conversions. Encrypted/dynamic disks, recovery, bootable rescue support, and broader boot-disk operations need separate implementations and release gates. File-system support varies across platforms; do not promise every MiniTool operation immediately.

Use exclusive access, backups, explicit target confirmation, and interruption/power-loss testing. A plan cannot promise general rollback after destructive filesystem changes. Test implementations against disposable disk images/virtual machines before touching user disks.

## Funding and distribution

The public website and immutable installer objects live on the SysCtrl Site, independently of the private source repository. OS/architecture choices come from a manifest that is switched only after mirrored bytes pass checksum verification. Donation configuration is shared by the app and site; no fabricated payment-success screen exists.

Google sign-in is selected and implemented with server-side sessions, pending owner credentials. Planned one-time pricing is US$0.50 / ₹49. Stripe hosted checkout requires an approved owner account; checkout remains disabled. See [PAYMENTS.md](PAYMENTS.md). Paid activation needs a server for verified webhooks and signed entitlements, plus cancellation/refund/offline behavior. Keep payment secrets off the client. See [PUBLISHING.md](PUBLISHING.md) for release/deployment operations.
