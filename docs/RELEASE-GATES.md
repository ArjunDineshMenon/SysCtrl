# SysCtrl desktop release gates

The current build is an unsigned public beta. Windows is the primary target; Linux and macOS remain experimental. A beta release and GitHub Pages site do not imply the stable-release gates below have passed.

## Automated checks

- `npm run build:ui`, `npm test`, and `npm run test:e2e`.
- Production website navigation, mobile layout, accessibility, and manifest-backed download checks with `npm run test:e2e:website`; release metadata tests with `npm run test:release`.
- Rust formatting, tests, and Clippy with warnings denied on Ubuntu, Windows, and macOS.
- Review dependency vulnerabilities and license changes; build from committed lockfiles.
- Test cached snapshots, sensor failures, alert persistence/cooldowns, missing-data charts, exports, and settings errors.

## Required manual validation

- Windows 10/11 on Intel/AMD CPUs, Intel/AMD/NVIDIA graphics, multiple volumes, and available batteries; compare NVIDIA NVML values with the vendor tool. Intel/AMD Windows GPU telemetry is currently unavailable.
- Ubuntu 24.04+ and Fedora with Intel/AMD CPUs, Intel/AMD/NVIDIA graphics, multiple volumes, and available fans. macOS Intel/Apple Silicon installation and basic monitoring need physical verification.
- Compare CPU/memory/process values against OS tools using matching intervals and units.
- Driver removal, external disk changes, resume from sleep, unreadable hwmon files, and permission denial.
- Clean install, upgrade, uninstall, startup, notification delivery, tray close/reopen, and metrics port conflicts.
- Keyboard-only operation, screen readers, light/dark themes, 200% scaling, and narrow windows.
- Folder picker selection/cancellation, links/junctions, protected folders, network filesystem stalls, scan cancellation, and honest partial logical-size totals.
- End-task ownership, process identity reuse, critical-process protection, unsaved-work confirmation, permission denial, and normal app exit handling.
- A 24-hour soak with bounded history, logs, and alert state; target median idle CPU <1%, RAM <200 MB, usable startup <3 seconds on a published reference machine.
- At least 30 beta testers across the advertised hardware coverage; no critical security, data-loss, or install defects.

## Features requiring external prerequisites

- Tuning candidate: follow [TUNING-VALIDATION.md](TUNING-VALIDATION.md). Licensed CPU write integrations and dedicated physical tuning evidence are missing. Keep CPU voltage/overclocking and GPU clock/voltage writes unavailable until their exact supported combinations are validated. Do not publish this candidate or replace download links based solely on mocked tests or policy readback.

- Signed updates: configure a trusted updater public key and HTTPS release endpoint, sign the built artifacts, and verify tamper/interruption scenarios.
- macOS: validate Apple Silicon and Intel, sign with Developer ID, and notarize before distributing.
- Windows: validate native hardware APIs and sign installers before a supported release.
- Fan control: currently disabled in both the UI/backend and helper. A supervised, authorized helper must verify per-driver PWM mapping, conservative minimum duty, write readback, watchdog, and automatic-mode recovery on timeout/crash/shutdown. Unsupported hardware remains read-only.
- GPU hotplug: discovery reconciles stable device IDs every 30 seconds with a 32-device session limit. Validate attach, removal, and reconnection on physical hardware.
- DIMM details and vendor-specific sensors remain unavailable until a tested collector exists. Do not claim feature parity across operating systems.

## Implemented versus future

Implemented: six-section interface, basic cross-platform OS telemetry, per-core CPU, Linux GPU/fan collectors, Windows NVIDIA NVML, isolated/background-aware collection, bounded read-only folder analysis, local settings, alerts, bounded session/network/disk history, processes, CSV export, battery readings where available, tray/startup preferences, redacted diagnostics, optional loopback metrics, update UI scaffolding, restrictive CSP, static GitHub Pages website, and manifest/checksum-backed release automation.

The Windows beta also includes supported NVIDIA power/clocks, compatible AMD ADLX voltage/frequency controls, five draft GPU profiles, and reviewed basic-disk create/resize/rename/format/delete/letter operations with on-demand size assessment, Windows optimization, and scan-only NTFS checking. Linux NVIDIA control is a preview with privilege limitations. These require physical-hardware validation before stable claims.

Future: physical-hardware certification, validated manual fan control and NVIDIA voltage curves, Intel/AMD Windows and native macOS GPU/thermal providers, offline partition relocation/merging, bootable Windows migration/cloning/recovery, recording, and commercial licensing. These features must not be advertised as ready or sold before their dedicated validation. Donations require the owner's verified payment details; Stripe and signed updates require external setup.
