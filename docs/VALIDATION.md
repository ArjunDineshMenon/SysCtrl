# Local validation: 0.2.0 preview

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
