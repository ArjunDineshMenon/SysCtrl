# SysCtrl 0.5 beta validation

Changes: bottom-anchored Support navigation; matching QR reveal labels; Tuning Pro preview with bounded sliders, five GPU-specific local draft slots, Windows AMD ADLX manual graphics tuning v2 voltage/maximum-frequency controls, and Linux NVIDIA discovery/privilege-checked controls. macOS tuning remains unavailable. Pro pricing and Google account setup are documented; Stripe checkout and paid activation stay disabled.

No physical GPU setters or physical disk mutations are run on the owner's computer. Native driver discovery is read-only. Windows CI exercises storage changes only on its newly created disposable virtual disk.

Validation includes exact QR payload checks at five resolutions; driver bounds, voltage steps, privileges, acknowledgment, partial failure and readback tests; malformed profile storage; UI profile persistence with zero write calls; AMD terms and voltage confirmation; sidebar placement; existing process/storage/settings workflows; light/dark accessibility; narrow windows; ten website routes; Google state/PKCE/session/CSRF and fail-closed payment tests. Native build and test results and public installer byte checks are recorded after release.

Remaining: physical AMD/NVIDIA Windows and Linux GPU testing, extended stability and recovery validation, signing/notarization, NVIDIA voltage curves, manual fan control, a narrowly scoped Linux privileged helper, macOS hardware tuning APIs, and Stripe/desktop licensing. Linux tuning writes currently require an already privileged process; the normal desktop app remains read-only there. WSL is not a desktop GPU tuning environment.
