# SysCtrl

A readable, private desktop system monitor built with Tauri 2, Rust, Next.js (App Router), React, and TypeScript.

**Public beta, version 0.6.1.** Windows is the primary beta target. Linux and macOS builds are experimental; sensor coverage depends on the operating system, hardware, and installed drivers. Installers are currently unsigned, and macOS builds are not notarized.

Visit [SysCtrl](https://sysctrl.arjundineshmenon1.chatgpt.site/) for public downloads, release notes, and support. Installers are mirrored independently of the private source repository, with OS/architecture requirements and SHA-256 checksums.

## Desktop features

- Home: readable CPU, memory, GPU, and network summaries; per-core CPU, cooling, and computer details expand when needed.
- Activity: searchable/sortable apps, confirmation before ending eligible tasks, bounded one-hour session history, exports, and persistent local alerts with sustained crossings and cooldowns. Task termination stays within your user permissions; Windows ends the process and Unix sends TERM.
- Storage: mounted volume capacity/activity and a cancellable, read-only native folder space analyzer. Largest files/folders are bounded; no cleanup or partition writes happen automatically.
- Tuning Pro preview: supported NVIDIA power/clocks on Windows and Linux; AMD voltage targets/offsets and maximum core frequency on compatible Windows ADLX drivers; bounded sliders, review, readback, and five per-GPU local draft profiles. NVIDIA voltage curves and manual fans remain unavailable. Linux writes require an already privileged process; a dedicated helper is pending.
- Storage tools: Windows selectable disk maps, popup resizing with draggable edges, unallocated-space creation and extension forms, guided NTFS size checks, reviewed resize and creation, non-formatting rename, drive optimization, online filesystem scans, data-volume format/delete, and drive-letter changes. Nonadjacent relocation and Windows migration remain unavailable. Typed confirmation, identity checks, protection gates, and a disposable-VHD integration test.
- Support: first-party support links and the owner-provided, verified donation QR, revealed on demand.
- Settings: light/dark/system themes, opt-in startup and close-to-tray, redacted diagnostics preview/export.
- Optional Prometheus exporter bound to `127.0.0.1`, with configurable port and runtime enable/disable.
- Isolated collection workers, slower background polling, structured IPC errors, restricted CSP, rotating local logs.
- Windows NVIDIA telemetry through the installed driver's NVML API; Linux Intel/AMD/NVIDIA/Asahi providers where available. Missing metrics stay unavailable.

**Manual fan control is disabled** in both the backend and helper until a supervised control service and hardware recovery paths pass safety validation. Windows release builds request administrator access. Linux and macOS monitoring need no privileged helper, permissive polkit policy, or udev rules. Do not run the Unix GUI as root.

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

Build platform-native installers with `npm run build`. Tauri selects Windows NSIS, Linux deb/AppImage, or macOS DMG configuration. Cross-platform releases are built on native private CI runners; WSL is useful for Linux code validation but does not certify hardware sensors or Linux desktop integration.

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

- `apps/desktop/`: Next.js App Router desktop interface, typed IPC bridge, session history, browser preview, and unit tests (exported statically to `apps/desktop/out/` for Tauri).
- `apps/website/`: Next.js App Router public pages and a Cloudflare Sites worker with immutable object-storage downloads.
- `packages/shared/`: Shared TypeScript contracts, formatting utilities, release/site helpers, theme tokens, and brand assets.
- `src-tauri/`: Rust collectors, OS/vendor adapters, alert state machine, settings, diagnostics, metrics.
- `tests/e2e/`: workflow/accessibility tests.

Monitoring is local and account-free. Settings are saved atomically in the OS app configuration directory. Corrupt settings are reported and preserved until the user saves. Missing sensor values stay missing throughout the UI and metrics.

GPU discovery runs in the background every 30 seconds. Workers use stable device IDs and reconnect without blocking other devices; discovery is bounded to 32 GPU identities per session. Fan/disk/network discovery is refreshed; physical hotplug/suspend coverage still needs validation.

## Website and donations

The website includes Downloads, Docs, Roadmap, Changelog, Support, Privacy, Terms, Donate, and Pro. Google sign-in is implemented but unavailable until owner credentials are configured. Planned one-time Pro pricing is US$0.50 / ₹49; Stripe checkout and paid activation are disabled. See [payment setup](docs/PAYMENTS.md). Run `npm run dev:website` or `npm run build:website` separately. Production links and assets use the Site origin root.

`public/product.json` controls public links and `donation_qr: { image_path }`. Put an owner-provided QR image in `public/donations/` and point `image_path` to `/donations/filename.png`. It must encode the supplied recipient details; verify the payment destination before publishing. No payment credentials belong in public files. A donation does not activate paid features or imply payment verification.

`public/releases.json` controls validated download artifacts. Release publication mirrors and verifies actual bytes before switching the public manifest. A platform with no verified artifact offers no download. Signed automatic updates, Stripe licensing, NVIDIA voltage curves, fan control, cloning, partition moving, and recovery remain in development. Windows disk and GPU controls still require the physical-hardware and recovery matrix before a stable release.

The core is MIT licensed; see [LICENSE](LICENSE). The AMD tuning component uses separately licensed SDK headers and requires its component terms, bundled in the app.
