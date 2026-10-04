# SysCtrl

A readable, private desktop system monitor built with Tauri 2, Rust, React, and TypeScript.

**Development preview, version 0.2.0.** Linux is the first production target. macOS and Windows have experimental read-only OS monitoring; GPU/thermal support and platform certification remain pending.

## Desktop features

- Overview: CPU, memory, Linux GPU sensors, mounted storage, network throughput, available fans and batteries.
- Processes: searchable/sortable running apps, per-core CPU convention, CSV export.
- Hardware: OS, CPU, firmware, and storage specifications; missing details clearly labeled.
- History: bounded one-hour session buffers, actual sample timestamps, visible gaps, and CSV export.
- Alerts: local persistent thresholds, five-second sustained crossings, hysteresis, cooldowns, session alert history.
- Settings: light/dark/system themes, opt-in startup and close-to-tray, diagnostics preview/export.
- Optional Prometheus exporter bound to `127.0.0.1`, with configurable port and runtime enable/disable.
- Isolated collection workers, structured IPC errors, restricted CSP, rotating local logs.

**Manual fan control is disabled** in both the backend and helper until a supervised control service and hardware recovery paths pass safety validation. This version needs no privileged helper, permissive polkit policy, or udev rules. Do not run the GUI as root.

## Development

Requires Node.js ≥22.12, Rust 1.97.1 (pinned by `rust-toolchain.toml`), and Tauri’s platform prerequisites.

Ubuntu dependencies:

```sh
sudo apt install build-essential libgtk-3-dev libwebkit2gtk-4.1-dev \
  libayatana-appindicator3-dev librsvg2-dev libssl-dev patchelf
npm ci
npm run dev
```

Preview the interface in a browser:

```sh
npm run dev:ui
# Open http://127.0.0.1:1420/?demo=1
```

Synthetic data appears only in explicitly labeled preview mode. An ordinary browser never displays invented readings. Native development can use `npm run dev -- -- --mock`.

Build Linux installers with `npm run build`. Native Windows/macOS bundle overrides are supplied automatically by Tauri platform config files; these builds remain experimental.

## Verification

```sh
npm run build:ui
npm test
npx playwright install chromium
npm run test:e2e
cargo test --manifest-path src-tauri/Cargo.toml --locked
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --locked -- -D warnings
```

See the [app roadmap](docs/APP-ROADMAP.md) and [release gates](docs/RELEASE-GATES.md) for remaining hardware, installation, accessibility, performance, and signing work. CI is configured to check the desktop on Linux, macOS, and Windows; release automation creates candidate artifacts rather than publishing an unvalidated build.

## Architecture

- `src/`: desktop interface, typed IPC contract, session history, browser preview, and unit tests.
- `src-tauri/`: Rust collectors, OS/vendor adapters, alert state machine, settings, diagnostics, metrics.
- `tests/e2e/`: workflow/accessibility tests.
- `website/`: draft static Astro website; website work follows desktop validation.

Monitoring is local and account-free. Settings are saved atomically in the OS app configuration directory. Corrupt settings are reported and preserved until the user saves. Missing sensor values stay missing throughout the UI and metrics.

GPU discovery runs in the background every 30 seconds. Workers use stable device IDs and reconnect without blocking other devices; discovery is bounded to 32 GPU identities per session. Fan/disk/network discovery is refreshed; physical hotplug/suspend coverage still needs validation.

## Website and future payments

The draft website includes Downloads, Docs, Roadmap, Changelog, Support, Privacy, Terms, and Donate. Run `npm run dev:website` or `npm run build:website` separately.

`public/product.json` controls public links and hosted donation options; `public/releases.json` controls validated download artifacts. Checkout and automatic updates remain inactive until the owner supplies approved payment details, a website URL, signing keys, and release endpoints. No credentials belong in these public files. Core features remain free; Pro extras and licensing are future work.

MIT licensed. See [LICENSE](LICENSE).
