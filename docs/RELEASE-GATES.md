# SysCtrl desktop release gates

The current build is a development preview. The website is a draft; app quality takes priority.

## Automated checks

- `npm run build:ui`, `npm test`, and `npm run test:e2e`.
- Rust formatting, tests, and Clippy with warnings denied on Ubuntu, Windows, and macOS.
- Review dependency vulnerabilities and license changes; build from committed lockfiles.
- Test cached snapshots, sensor failures, alert persistence/cooldowns, missing-data charts, exports, and settings errors.

## Required manual validation

- Ubuntu LTS and Fedora with Intel/AMD CPUs, Intel/AMD/NVIDIA graphics, multiple volumes, and available fans.
- Compare CPU/memory/process values against OS tools using matching intervals and units.
- Driver removal, external disk changes, resume from sleep, unreadable hwmon files, and permission denial.
- Clean install, upgrade, uninstall, startup, notification delivery, tray close/reopen, and metrics port conflicts.
- Keyboard-only operation, screen readers, light/dark themes, 200% scaling, and narrow windows.
- A 24-hour soak with bounded history, logs, and alert state; target median idle CPU <1%, RAM <200 MB, usable startup <3 seconds on a published reference machine.
- At least 30 beta testers across the advertised hardware coverage; no critical security, data-loss, or install defects.

## Features requiring external prerequisites

- Signed updates: configure a trusted updater public key and HTTPS release endpoint, sign the built artifacts, and verify tamper/interruption scenarios.
- macOS: validate Apple Silicon and Intel, sign with Developer ID, and notarize before distributing.
- Windows: validate native hardware APIs and sign installers before a supported release.
- Fan control: currently disabled in both the UI/backend and helper. A supervised, authorized helper must verify per-driver PWM mapping, conservative minimum duty, write readback, watchdog, and automatic-mode recovery on timeout/crash/shutdown. Unsupported hardware remains read-only.
- GPU hotplug: discovery reconciles stable device IDs every 30 seconds with a 32-device session limit. Validate attach, removal, and reconnection on physical hardware.
- DIMM details and vendor-specific sensors remain unavailable until a tested collector exists. Do not claim feature parity across operating systems.

## Implemented versus future

Implemented: redesigned interface, basic cross-platform read-only OS telemetry, Linux GPU/fan collectors, isolated collection, local settings, alerts, bounded session history, processes, CSV export, network throughput, disk activity, battery readings where available, tray/startup preferences, redacted diagnostics, optional loopback metrics, update UI scaffolding, and restrictive CSP.

Future: physical-hardware certification, validated manual fan control, rich macOS/Windows GPU/thermal providers, Pro dashboards/long history/recording, and commercial licensing. These features must not be advertised as ready.
