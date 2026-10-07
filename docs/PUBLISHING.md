# Publishing SysCtrl

The public website is https://arjundineshmenon.github.io/SysCtrl/. GitHub Pages uses the repository's Actions publishing source; no separate hosting account or server is required.

## Website

Changes to `website/`, public configuration, or the website workflow deploy from `main` after production-build browser checks. Pages has `contents: read`; only its deployment job has `pages: write` and `id-token: write`. Actions are pinned by commit.

`npm run test:e2e:website` builds and serves the actual `/SysCtrl/` project path. It checks navigation, accessibility, mobile layout, downloads, and donation configuration. The build copies public release/donation assets into the site; secrets never belong in this directory.

## Beta installers

1. Keep `package.json`, `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, and `src-tauri/tauri.conf.json` versions aligned.
2. Commit and push the reviewed source and lockfiles to `main`.
3. Run **SysCtrl preview release** in Actions, initially with `publish=false` if reviewing artifacts. Choose a fresh immutable tag such as `v0.3.0-beta.1`.
4. To publish, run it with `publish=true`. Windows, Ubuntu 24.04, and macOS runners execute checks and build NSIS, deb/AppImage, and universal DMG installers. The browser job verifies the app and website.
5. Only after every required job passes, a release job creates a draft prerelease, uploads installers, `SHA256SUMS`, and `releases.json`, then publishes it. Published tags cannot be overwritten by the script; use a new beta number.
6. A successful release workflow triggers Pages to reload the public manifest. The site validates asset URLs, sizes, and any GitHub-provided SHA-256 digests. It never invents installer links.

Run `node scripts/verify-published-release.mjs v0.3.0-beta.1` to stream every public installer and compare its actual bytes and SHA-256 to the release manifest. It downloads without executing installers or storing their contents. Check the live OS/architecture chooser after Pages refreshes.

The current beta is unsigned. macOS ad-hoc signing is not Developer ID signing or notarization. Platform-native build success is not evidence of physical hardware certification. Do not promote this beta to stable until the manual gates in [RELEASE-GATES.md](RELEASE-GATES.md) pass.

## Payments and updates

For a GPay donation QR, configure `public/product.json` with the verified owner-provided image, recipient name, and UPI ID. The app and website share the same configuration. Without these details both show an honest unavailable state. The QR never unlocks Pro.

Stripe checkout/donations can use owner-created hosted HTTPS checkout links on the allowlisted Stripe domains. Paid entitlements require a separate server that verifies signed webhooks and issues validated licenses; GitHub Pages cannot run that server. There is no paid checkout or licensing service in this beta.

Signed updates require securely stored signing keys, a configured public key/HTTPS endpoint, signed bundles, and interruption/tampering tests. The updater remains disabled until these exist. Keep private keys in GitHub Actions secrets, never repository files.
