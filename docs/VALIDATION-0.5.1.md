# SysCtrl 0.5.1 beta validation

## Changes and cause

The original public `/SysCtrl/` website was still serving 0.3.0 even though the alternate Site served 0.5.0. Its publishing workflow had been removed. Restored that workflow with the correct `/SysCtrl/` asset base, the shared donation PNG, a public release manifest, and verified first-party installer links. Both addresses are now part of release delivery checks.

The old Windows ICO was only 268 bytes. Replaced desktop branding with renders of the original website vector `website/public/favicon.svg`, including six Windows icon resolutions, macOS ICNS and Linux PNGs. The sidebar imports the same vector. No screenshot was used as an icon source. Version 0.5.1 preserves the existing 0.5 tuning, storage and monitoring behavior.

## Verification

- Local production UI build, 15 unit tests, 16 app browser tests, 5 website browser tests, 6 website asset/Worker/account tests, 4 release metadata tests and original QR payload checks passed. All website browser checks passed again after the public manifest switched to 0.5.1.
- Release workflow `37787494309` passed on Windows, Linux and macOS for immutable tag `v0.5.1-beta.1`, application source `3348947`. Native checks, the real disposable Windows VHD integration test and all four installers passed. No physical GPU or host-disk writes were performed.
- The actual Windows installer was extracted without execution. Its executable reports product/file version 0.5.1, requests administrator access, and embeds all six icon images from the canonical vector render. Its checksum matches the published release file. No installer or elevated app was executed on the owner's computer.
- The actual macOS DMG contains app version 0.5.1 and the exact rendered ICNS. All three PNG icons in the Linux Debian package match the original vector renders. These checks inspect package contents without installing the app.
- All four private release downloads passed size and SHA-256 verification before mirroring. All four first-party downloads passed anonymous full-byte verification before links switched, and again after the final Site deployment. Windows: 4,625,105 bytes; Debian: 8,052,812; macOS universal: 12,637,555; AppImage: 86,399,480.
- Site version 10 deployed successfully from Site source `3da50b3165e43ff897a884977584b8dffee71a0b`. Live browser checks passed on all 10 routes, requiring the live 0.5.1 manifest to equal the intended manifest, all four installer links, mobile/desktop QR decoding, OS selection, and an actual Windows download with matching SHA-256.
- Independent hosted-runner verification `37790434705` passed after publication, downloading all four public 0.5.1 installers with full size and SHA-256 verification.
- Corrected Pages workflow `37790678838` deployed successfully. Live browser verification passed at the exact original address `https://arjundineshmenon.github.io/SysCtrl/`: all 10 pages, exact intended 0.5.1 manifest, all four installer links, OS chooser, donation reveal/hide, original payment payload at mobile/desktop sizes and an actual Windows button download with matching checksum. The application source repository remains private.

The first final Pages deployment encountered an artifact indexing race: upload finalized successfully, but deploy-pages immediately listed zero artifacts. Added a bounded check for the exact uploaded artifact ID before deployment. The release-verification script also rejects a live manifest that differs from the intended manifest. During Site propagation, one check briefly saw the previous manifest, then passed against the new one; download links were switched only after the files were already verified.

Remaining beta limitations are unchanged: unsigned Windows installers, macOS notarization and clean-install validation, physical GPU validation and unsupported tuning controls, Linux privilege-helper work, and owner-configured Google OAuth/Stripe/paid activation. See [0.5 validation](VALIDATION-0.5.md) and [payments setup](PAYMENTS.md).
