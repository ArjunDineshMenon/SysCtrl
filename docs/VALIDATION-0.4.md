# Validation: 0.4.0 beta

Verified in this workspace on 8 October 2026:

| Check | Result |
| --- | --- |
| Configuration, TypeScript, optimized UI | Passed |
| Frontend unit tests | 13 passed |
| Desktop browser workflows | 14 passed, including disk preview/confirmation/expiry/navigation locking and tuning bounds/confirmation/failure/readback |
| Website browser workflows | 4 passed, nine routes, accessibility, mobile, OS chooser, and donation reveal |
| Release metadata tests | 4 passed |
| Website assets and download worker | 3 passed, including upload authorization, immutable allowlist, SHA-256 storage validation, and ranges |
| Native unit tests on platform CI | 39 Windows, 41 Linux, 39 macOS passed |
| Elevated Windows VHD integration | Passed again in 2m13s with asserted detach/removal; real create/resize/format/delete/letter operations, file preservation, open-file protection, stale plans, and unchanged host layouts |
| Windows formatting and strict Clippy | Passed |
| Native Windows WebView | Passed real per-core telemetry, process protection, settings restoration, redacted diagnostics, loopback metrics and port conflicts, disk inventory, tuning discovery, write-rejection gates, donation toggle, and navigation |
| Actual Windows donation screenshot | Decodes to the exact original payment-request bytes |
| Actual public desktop/mobile donation screenshots | Both decode to the exact original payment-request bytes |
| Public downloads after private-source migration | All four 0.3 installers streamed anonymously and matched SHA-256 and byte counts; actual website Windows-button download also passed |
| Published 0.4 installers | Windows NSIS, Linux deb/AppImage, and universal macOS DMG built on native runners; all four mirrored public files passed full SHA-256 and byte-count checks without credentials |
| Packaged Windows privilege manifest | Extracted the actual app executable from the verified installer and parsed its PE manifest resource: requireAdministrator, uiAccess=false |
| Live 0.4 website | All nine routes, source-link absence, desktop/mobile exact QR payload, OS chooser, and actual Windows-button download SHA-256 passed |
| Independent public-download CI | Passed for all four 0.4 installers from an external runner without download credentials |

The public 0.4 release is available at https://sysctrl.arjundineshmenon1.chatgpt.site/downloads/. Site version 6 preserves immutable 0.3 downloads and serves 0.4 from first-party object storage. No public source-repository redirect or authentication is required. The old private-source release URLs are intentionally not the distribution endpoint.

The first elevated storage integration run caught a 45-second inventory timeout before creating a VHD or requesting a disk change. Disk browsing now omits global NTFS shrink-limit analysis. An explicit resize preview queries only the selected partition, repeats bounds before application, and shows the range in its review. Encryption queries have a bounded CIM timeout and retain unknown-encryption protection. The embedded storage script travels through a fixed stdin loader to avoid Windows command-line length limits; JSON remains separately parsed data.

No physical disk or GPU settings were changed on the user's PC. The Windows CI test creates its own 512 MiB VHDX, resolves its stable identity, performs operations only on that fixture, compares host-disk layouts, and detaches/removes the fixture afterward. Publication requires that integration test to pass.

The first successful operation run detached its image, but Dismount-DiskImage output polluted the cleanup JSON and left the disposable file on the ephemeral runner. The fixture now suppresses that command output and explicitly asserts removal of its owned directory. The fresh cross-platform CI run passed, including the same real Windows storage operations and confirmed fixture detach/file removal. Source visibility was checked again after publication and remains private.

See [QR validation](QR-VALIDATION.md) for exact payload verification, [publishing](PUBLISHING.md) for the immutable mirror sequence, and [release gates](RELEASE-GATES.md) for remaining physical-hardware, clean-install, signing, recovery, soak, and commercial release requirements. This beta does not provide voltage control, manual fan control, partition moving/cloning/recovery, paid entitlements, Stripe integration, or signed updates.
