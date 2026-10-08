# Publishing SysCtrl

The public website is also served at https://arjundineshmenon.github.io/SysCtrl/. Installers are streamed from https://sysctrl.arjundineshmenon1.chatgpt.site/, which hosts the matching full website and account API. Both website addresses must be updated for each release; updating only the latter leaves the original download page stale. The application source repository stays private. Public pages and release metadata must not link to the source host. Preserve required third-party license notices.

## Build and release

1. Keep the application, Cargo, Tauri, lockfile, and website versions aligned. Run the configuration, UI, native, and browser checks.
2. Push reviewed source to the private build repository. Run **SysCtrl preview release** with a fresh immutable tag matching the new package version and `publish=true`. Never reuse an existing tag or installer filename.
3. All three native runners and browser tests must pass before private release assets are published. Windows additionally exercises real create/resize/rename/scan/optimization/format/delete/letter operations on a newly created disposable VHDX. It never targets a host disk.
4. Download the release manifest and installers through the authenticated private build service. Verify filenames, versions, byte sizes, and SHA-256 values. Never publish authenticated source-host URLs as download links.

## Mirror before switching links

1. Reuse `website/site-host/.openai/hosting.json` and its existing Site project. Do not create a replacement Site.
2. Keep `public/releases.json` on the currently working release. Set `SITE_URL` to the Site origin and `SITE_INSTALLER_MANIFEST` to the newly built private manifest, then run `node website/scripts/prepare-sites.mjs`. This adds immutable allowlisted filenames while retaining older downloads.
3. Use the Sites skill's official source workflow to build, validate, push, package, save, and deploy the worker. Runtime upload credentials belong in the Site's secret environment variables, never source files or command arguments.
4. Run `node scripts/mirror-installers.mjs <private-manifest.json> <installer-directory>`. Supply the upload token on its hidden stdin prompt. It validates local bytes, uploads only allowlisted files, and downloads each result anonymously to verify its exact bytes. Existing installer names cannot be overwritten.
5. Run `scripts/sync-release-manifest.mjs` with private-build authentication in the process environment. It verifies source asset metadata and mirrored headers before writing first-party URLs to `public/releases.json`.
6. Rebuild and deploy the final Site with that public manifest. Run `node scripts/verify-published-release.mjs` and browser checks against the live site without credentials. Check the OS chooser, actual Windows button download, QR reveal, mobile layout, and source-link absence.
7. Commit and push the verified public manifest. Run **Publish SysCtrl website** to build the `/SysCtrl/` static site and deploy it to the existing Pages project. This workflow verifies every public installer before publication and includes the donation image and `releases.json`. It also runs on relevant source pushes; use an explicit dispatch after a commit marked to skip push workflows.
8. Run `node scripts/verify-website.mjs https://arjundineshmenon.github.io/SysCtrl/` and `node scripts/verify-website.mjs https://sysctrl.arjundineshmenon1.chatgpt.site/`. These checks require the live manifest to equal the local published manifest, exercise all installer links and the Windows download, and decode the displayed QR at mobile and desktop sizes.

The worker streams installers from object storage; it does not redirect visitors to the private repository. Old published installer objects remain immutable. A failed build or upload must leave current download links intact.

## App branding

The canonical logo is the original vector in `website/public/favicon.svg`. Run `node scripts/generate-icons.mjs` to render Windows ICO (16–256 pixels), macOS ICNS, and native-resolution PNG assets. Do not upscale a screenshot or a tiny ICO. The app imports this same vector for its sidebar. Commit the generated desktop assets before building installers; website changes alone cannot replace icons inside an already published installer. Each icon change requires a fresh app version and immutable installers.

## Donations, payments, and updates

The app and website share `public/product.json` and the verified PNG in `public/donations/`. Only the image path is public configuration; name and UPI text are not displayed. The payment request necessarily contains recipient details. See [QR validation](QR-VALIDATION.md). QR contributions do not automatically confirm payment or unlock Pro.

Stripe and paid entitlements need an owner-configured payment account and a server that validates signed webhooks and issues verifiable licenses. No paid checkout or licensing service is configured in this beta.

Signed updates need securely stored signing keys, configured verification keys/endpoints, signed bundles, and interruption/tampering tests. Keep private keys out of source. Windows installers remain unsigned; macOS is not notarized. Complete [release gates](RELEASE-GATES.md) before promoting to stable.
