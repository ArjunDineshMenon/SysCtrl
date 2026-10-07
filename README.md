# SysCtrl

A readable, private desktop system monitor built with Tauri 2, Rust, React, and TypeScript.

**Public beta, version 0.3.0.** Windows is the primary beta target. Linux and macOS builds are experimental; sensor coverage depends on the operating system, hardware, and installed drivers. Installers are currently unsigned, and macOS builds are not notarized.

Visit [SysCtrl](https://arjundineshmenon.github.io/SysCtrl/) for downloads, release notes, and support. Available installers come from [GitHub Releases](https://github.com/ArjunDineshMenon/SysCtrl/releases), with OS/architecture requirements and SHA-256 checksums.

## Desktop features

- Home: readable CPU, memory, GPU, and network summaries; per-core CPU, cooling, and computer details expand when needed.
- Activity: searchable/sortable apps, confirmation before ending eligible tasks, bounded one-hour session history, exports, and persistent local alerts with sustained crossings and cooldowns. Task termination stays within your user permissions; Windows ends the process and Unix sends TERM.
- Storage: mounted volume capacity/activity and a cancellable, read-only native folder space analyzer. Largest files/folders are bounded; no cleanup or partition writes happen automatically.
- Tuning: accurate availability information for planned advanced controls. Overclocking, undervolting, and manual fan writes are unavailable.
- Support: website/support links and optional owner-configured donation QR or hosted checkout. Missing payment details stay unconfigured.
- Settings: light/dark/system themes, opt-in startup and close-to-tray, redacted diagnostics preview/export.
- Optional Prometheus exporter bound to `127.0.0.1`, with configurable port and runtime enable/disable.
- Isolated collection workers, slower background polling, structured IPC errors, restricted CSP, rotating local logs.
- Windows NVIDIA telemetry through the installed driver's NVML API; Linux Intel/AMD/NVIDIA/Asahi providers where available. Missing metrics stay unavailable.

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

Build platform-native installers with `npm run build`. Tauri selects Windows NSIS, Linux deb/AppImage, or macOS DMG configuration. Cross-platform releases are built on native GitHub Actions runners; WSL is useful for Linux code validation but does not certify hardware sensors or Linux desktop integration.

## Verification

```sh
npm run build:ui
npm test
npx playwright install chromium
npm run test:e2e
npm run test:release
npm run test:e2e:website
cargo test --manifest-path src-tauri/Cargo.toml --locked
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --locked -- -D warnings
```

See the [app roadmap](docs/APP-ROADMAP.md), [release gates](docs/RELEASE-GATES.md), and [publishing guide](docs/PUBLISHING.md) for remaining hardware, installation, accessibility, performance, and signing work. CI checks the desktop on Linux, macOS, and Windows. Preview publication is explicitly requested through a workflow input after installer and browser checks pass.

## Architecture

- `src/`: desktop interface, typed IPC contract, session history, browser preview, and unit tests.
- `src-tauri/`: Rust collectors, OS/vendor adapters, alert state machine, settings, diagnostics, metrics.
- `tests/e2e/`: workflow/accessibility tests.
- `website/`: static Astro site deployed to GitHub Pages, with manifest-backed installer choices.

Monitoring is local and account-free. Settings are saved atomically in the OS app configuration directory. Corrupt settings are reported and preserved until the user saves. Missing sensor values stay missing throughout the UI and metrics.

GPU discovery runs in the background every 30 seconds. Workers use stable device IDs and reconnect without blocking other devices; discovery is bounded to 32 GPU identities per session. Fan/disk/network discovery is refreshed; physical hotplug/suspend coverage still needs validation.

## Website and donations

The website includes Downloads, Docs, Roadmap, Changelog, Support, Privacy, Terms, and Donate. Run `npm run dev:website` or `npm run build:website` separately. Internal links and assets work under the GitHub Pages `/SysCtrl/` project path.

`public/product.json` controls public links and optional `donation_qr: { image_path, recipient_name, upi_id }` or hosted checkout URLs. Put an owner-provided QR image in `public/donations/` and point `image_path` to `/donations/filename.png`. It must encode the supplied recipient details; verify the payment destination before publishing. No payment credentials belong in public files. A donation does not activate paid features or imply payment verification.

`public/releases.json` controls validated download artifacts. Pages builds load the newest published release manifest and check it against GitHub's asset metadata. A platform with no verified artifact offers no download. Signed automatic updates, Stripe licensing, overclocking/undervolting, and partition modification remain unavailable pending their dedicated implementation and validation.

MIT licensed. See [LICENSE](LICENSE).
