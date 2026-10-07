# SysCtrl product roadmap

SysCtrl is a minimal PC companion with a free, account-free monitoring core and optional donations. Windows is the primary commercial target. Linux monitoring remains available and macOS is experimental. The public beta is a meaningful first release, not feature parity with every hardware and partition utility.

## Version 0.3.0 beta

- Home: CPU, memory, graphics, and network summaries; expandable per-core CPU, cooling, and hardware details; selection for multiple GPUs.
- Activity: apps, session history, and alerts in focused tabs. Search/sort, exported CSV, sustained local alert thresholds, and clear sampling gaps.
- Storage: mounted volume capacity and activity plus a native-selected, read-only folder space analyzer with progress, stop, largest files/folders, and explicit partial results.
- Tuning: truthful capability information. No fake sliders, payment wall, or hardware writes.
- Support: shared donation configuration and support/release links. A GPay QR requires the actual owner-provided asset and recipient data.
- Settings: themes, optional startup/tray behavior, diagnostics review, optional loopback metrics. Monitoring stays local.

Separate collector workers isolate slow drivers. Polling slows when hidden/minimized; battery probes run independently. Charts only render active sections and histories/logs/scan results stay bounded. Lightweight targets are median idle CPU below 1%, total process-tree memory below 200 MB, and usable startup below 3 seconds on a published reference machine. These are targets until measured, not current marketing claims.

## Stable monitoring release

Complete [RELEASE-GATES.md](RELEASE-GATES.md): Windows/Linux/macOS physical hardware and clean install matrices, sleep/hotplug/error cases, accessibility, notification delivery, 24-hour soak, and published resource measurements. Sign Windows installers; sign/notarize macOS bundles. Configure and test signed updates. Add native Intel/AMD Windows and macOS hardware providers with a documented compatibility table.

Next useful free additions include notification test/mute, supported startup-app inspection, localization, long-session recording with explicit retention, and better hardware metadata where the OS exposes it. Keep common actions readable and put advanced details behind expansion.

## Tuning Pro

Overclocking, undervolting, and fan profiles require separate vendor/platform adapters and an authenticated, narrowly scoped privileged helper. Detect capabilities per device. Validate limits, read back every change, restore known settings on timeout/crash, and leave startup auto-apply disabled by default. Test recovery and driver changes on physical hardware before charging for supported controls. Sell guided profiles, convenience, and support only after that evidence exists.

## Storage Pro

Build a physical-disk/partition model with stable identities and a queued operation preview first. Stage supported create/delete/format/label/drive-letter and shrink/extend operations, then move/split/merge/align/clone and carefully scoped conversions. Boot disk, encrypted/dynamic disk, recovery, and bootable rescue support need separate testing and release gates. File-system support varies across platforms; do not promise every MiniTool operation immediately.

Use exclusive access, backups, explicit target confirmation, and interruption/power-loss testing. A plan cannot promise general rollback after destructive filesystem changes. Test implementations against disposable disk images/virtual machines before touching user disks.

## Funding and distribution

The static website lives on GitHub Pages and installers live in GitHub Releases. OS/architecture choices come from a verified manifest with checksums. Donation configuration is shared by the app and site; no fabricated QR or payment-success screen exists.

Later Stripe hosted checkout requires an approved owner account. Paid activation needs a server for verified webhooks and signed entitlements, plus cancellation/refund/offline behavior; Pages cannot run it. Keep payment secrets off the client. See [PUBLISHING.md](PUBLISHING.md) for release/deployment operations.
