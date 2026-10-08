# Validation: 0.3.0 beta

Historical validation is retained below. Current work is recorded in [0.4 validation](VALIDATION-0.4.md). Public downloads moved to the [SysCtrl website](https://sysctrl.arjundineshmenon1.chatgpt.site/downloads/) on 8 October 2026; old source-host links no longer provide anonymous downloads.

Verified on 7 October 2026 in this workspace:

| Check | Result |
| --- | --- |
| TypeScript / optimized UI build | Passed |
| Frontend unit tests | 13 passed |
| Desktop browser workflows | 8 passed; light/dark, six sections, tabs, scanner, task confirmation, 680px layout |
| Website browser workflows | 4 passed; nine production routes under /SysCtrl/, mobile layout, navigation, downloads, and accessibility |
| Release metadata tests | 4 passed; rejects stale version/tag, incorrect labels, duplicates, missing checksums, and external download URLs |
| Shared QR asset integration test | Passed |
| Native Rust tests | 20 Windows / 23 Ubuntu WSL passed |
| Strict Clippy / formatting | Passed on Windows and WSL |
| GitHub Actions workflow lint | Passed with actionlint 1.7.12 |
| npm audit | 0 reported vulnerabilities |
| Packaged native Windows | Passed real per-core telemetry, process list/protected end-task IPC, persistent settings, redacted diagnostics, loopback metrics/port conflicts, storage IPC, hardware-write gates, Support configuration fetch, and navigation |
| Local Windows installer | NSIS built successfully, 3.44 MiB, unsigned |

Native testing caught a packaged CSP error in the Support configuration fetch. Adding same-origin access to `connect-src` fixed it; the packaged check passed after rebuilding. No remote endpoints were added to the app's data connections.

A short 25-second foreground observation including SysCtrl's WebView2 children measured median CPU about 0.05% of this machine, about 208 MiB private committed memory, and about 425 MiB summed working sets. Shared resident pages may be counted multiple times in summed working sets, and committed bytes are not resident RAM. This was a development check with a temporary debugger, not a soak or evidence that the total-memory target passes. Further memory/startup measurements and optimization remain required.

A second 25.7-second observation without debugging, after a hidden launch and three-second warmup, measured 0.223% total-machine CPU on 12 logical processors, 140.54 MiB private resident working set across the seven app/WebView2 processes, and 201.25 MiB private committed memory. Summed working sets were 397.14 MiB and include shared pages more than once. CPU used initial/final counters for unchanged process identities. These observations are encouraging but do not establish a full-day resource budget or usable startup time.

End-task tests spawned and ended only their own harmless ping/sleep children. No existing user process was terminated. The seconds-resolution UI start time retains a theoretical same-second PID reuse case; Windows repeats identity/ownership/protection checks on one retained native handle. Unix TERM delivery remains subject to normal OS process races and permissions.

Native folder picker/Save dialog interaction, OS notification delivery, clean install/upgrade/uninstall, macOS physical behavior, and the full hardware/soak/signing matrix still require manual validation. WSL code checks do not certify native Linux desktop integration. Advanced hardware controls, partition writes, paid licensing, Stripe, and signed updates remain unavailable. Donation data is unset until the owner supplies verified details.

Remote CI also passed on Windows, Ubuntu 24.04, and macOS (20/23/21 Rust tests respectively), plus the browser job: [run 37622895143](https://github.com/ArjunDineshMenon/SysCtrl/actions/runs/37622895143). GitHub Pages deployed successfully, and all nine live pages passed desktop/mobile navigation, screenshot, OS chooser, accessibility, and overflow checks. Installer publication and live download verification are recorded below when complete. See [RELEASE-GATES.md](RELEASE-GATES.md) and [PUBLISHING.md](PUBLISHING.md).

The [0.3.0 beta release](https://github.com/ArjunDineshMenon/SysCtrl/releases/tag/v0.3.0-beta.1) is public after [all installer/browser/publication jobs passed](https://github.com/ArjunDineshMenon/SysCtrl/actions/runs/37622946740). It contains Windows NSIS, Linux deb/AppImage, and universal macOS DMG installers, checksums, and a release manifest. [Pages refreshed successfully](https://github.com/ArjunDineshMenon/SysCtrl/actions/runs/37624705525); live OS/architecture panels match all four artifact URLs, checksums, requirements, and signing disclosures. An actual Windows button click started the expected browser download. Mobile download panels passed accessibility/overflow checks.

[Public download integrity verification passed](https://github.com/ArjunDineshMenon/SysCtrl/actions/runs/37625178649): a GitHub runner streamed all four publicly hosted installers and matched their actual byte counts and SHA-256 values to the manifest. A first local attempt encountered a network connection reset; the hosted check completed successfully. The verification workflow can be run manually and runs after successful preview-release workflows.

## Earlier validation: 0.2.0 preview

Verified on 4 October 2026 in this workspace:

| Check | Result |
| --- | --- |
| TypeScript check and optimized frontend build | Passed |
| Frontend unit tests | 9 passed |
| Browser workflow tests | 4 passed |
| Accessibility automation | No serious/critical axe violations across six pages in light/dark themes |
| Narrow-window layout | All six pages fit a 680px viewport without page overflow |
| Rust tests, native Windows | 13 passed |
| Rust tests, Ubuntu 26.04 WSL | 15 passed, including Linux counter/AMD clock cases |
| Rust formatting and Clippy with warnings denied | Passed on Windows and WSL |
| npm dependency audit | 0 known vulnerabilities reported |
| Native Windows standalone app | Live telemetry, process IPC, settings validation/persistence, redacted diagnostics, local metrics/port conflicts, invalid exports, gated fan writes, and navigation passed |
| Native Linux WSL startup | Started as the normal user; live CPU, memory, and storage metrics verified |
| Windows preview artifact | Standalone executable and NSIS installer built; unsigned, experimental |

Browser tests use explicitly labeled synthetic data. The native tests above use actual OS telemetry. WSL startup emitted Mesa/EGL and GTK/appindicator warnings; Linux desktop rendering and integration need physical-machine validation. macOS was not available locally. Cross-platform CI is configured but has not been run on a remote runner in this session.

Native Save dialog selection/cancellation and OS notification delivery still need manual testing. No installer has been installed/uninstalled as part of this check. No soak, physical GPU/fan certification, update signature/tamper test, or public release has been completed. See [release gates](RELEASE-GATES.md).

## Repeat the Windows IPC check

Build the app, launch it with a temporary loopback-only WebView debugging port, then run `npm run test:native:windows`. In PowerShell:

```powershell
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = '--remote-debugging-port=9223 --remote-debugging-address=127.0.0.1'
Start-Process ./src-tauri/target/release/sysctrl.exe -WindowStyle Hidden
npm run test:native:windows
```

Wait for the app to load before running the test. The check temporarily changes settings and tests metrics on ports 19184 and 19185; it restores the original preferences in `finally`. Both ports must be free. Close the test app and remove the debugging environment variable afterward. Debugging access is for local development only.
