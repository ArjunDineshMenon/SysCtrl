# SysCtrl app roadmap

## Current implementation: 0.2.0 development preview

The desktop has a new React/TypeScript interface with restrained colors, readable tables, keyboard focus states, and light/dark/system themes. Overview, Processes, Hardware, History, Alerts, and Settings share one layout.

Core telemetry runs locally. Independent Rust workers isolate slow or failed hardware reads. Missing readings remain unavailable; timestamped caches expire, failed collectors back off, and GPU discovery reconciles stable identities in the background. History and worker counts are bounded.

Preferences persist atomically. Alerts use sustained thresholds, hysteresis, cooldowns, and stable device IDs; missed intervals after sleep do not count toward sustained crossings. CSV and diagnostic exports use native Save dialogs. Diagnostics redact hostnames, paths, network/process names, and hardware IDs. Startup, tray behavior, and the loopback metrics exporter are opt-in.

Linux retains available CPU thermal, AMD/Intel/NVIDIA/Asahi graphics, and fan readings. Windows and macOS share real read-only CPU, memory, process, storage, network, and available battery telemetry. Their richer hardware providers and distribution remain experimental. Unsupported details are labeled unavailable.

## Next: prove the Linux release

1. Run the physical-hardware matrix in [release gates](RELEASE-GATES.md), including Intel, AMD, and NVIDIA drivers; compare values against OS tools with matching intervals.
2. Validate hotplug, suspend/resume, unreadable sensors, notification delivery, occupied metrics ports, tray behavior, and startup on supported desktops.
3. Build installers on the oldest advertised distribution. Test clean install, upgrade, uninstall, and missing dependencies. WSL validates Linux code and basic OS telemetry; it does not certify physical sensors or desktop integration.
4. Complete keyboard/screen-reader checks and 200% scaling. Run a 24-hour soak and publish measured CPU, memory, and startup results.
5. Recruit a small beta hardware cohort, fix reported defects, then configure signed updates and publish a versioned compatibility table.

Do not call the app production-ready until these gates have evidence. Keep the public download channel closed until candidate artifacts pass them.

## Useful app additions after the beta

- Per-core CPU views and a graphics-device selector for multi-GPU computers.
- Network and disk activity history, recording with a retention limit, and saved report sessions.
- Alert profiles, disk-specific thresholds, and notification test/mute controls.
- Better hardware names and tested DIMM metadata without recurring privileged probes.
- Localization, configurable text density, and accessible chart alternatives.
- Optional fan control only after a dedicated authorized helper, verified driver mapping, watchdog, and automatic-mode recovery are implemented and tested.

Expand platform coverage in order: native macOS providers and signed/notarized bundles, then native Windows GPU/thermal providers and signed installers. Require platform-specific evidence before advertising feature parity.

## Later: distribution and funding

Finish the download website after the app beta. Show versioned release notes, compatibility, checksums, and verified artifacts. Add owner-approved hosted donation links in the website and existing app support section. Keep core monitoring free and account-free. Consider paid recording/dashboard extras only after the free product is reliable.

The current website is a draft; payment checkout and automatic updates are inactive. No payment credentials, signing keys, publishing, or deployment are part of this local implementation.
