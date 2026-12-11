# SysCtrl website

Next.js App Router produces a static export (`out/`). Product settings and the public release manifest live in the shared root `public/` folder. The build script runs `scripts/postbuild-csp.mjs` to externalize inline scripts for strict CSP compliance and copies the configured donation QR image; a missing QR stays visibly unconfigured. Donation images are loaded only after the visitor selects **Show donation QR**.

## Local checks

Run `npm run build:website` and `npm run test:e2e:website` from the repository root. Run `npm run test:assets --workspace apps/website` for QR copying and installer storage contract checks. `SITE_URL` sets the canonical origin, `SITE_BASE_PATH` sets the routing prefix, and `SITE_DOWNLOAD_ORIGIN` selects the mirrored installer origin.

## Sites hosting

The owner-private Sites project is `appgprj_6ac65b69b2cc81919c82df53e1f59276` at `https://sysctrl.arjundineshmenon1.chatgpt.site`. Its separate private source checkout is `apps/website/site-host/`, ignored by the parent repository. Retain its `.openai/hosting.json` and installer allowlist across builds. Runtime storage uses the `BUCKET` R2 binding and the secret `INSTALLER_UPLOAD_TOKEN`.

Use the Sites skill's source workflow helper to push, package, save, and deploy. `node apps/website/scripts/prepare-sites.mjs` prepares the static content and Worker from the current public manifest, with `SITE_URL` set to the deployed origin. Packaging rejects public source-host references and inline scripts that would conflict with the content security policy.

The optional `SITE_INSTALLER_MANIFEST` path expands the installer allowlist from a separately verified new manifest without changing the publicly displayed release. This permits a release in two phases:

1. Prepare and deploy the expanded allowlist while keeping the existing public manifest.
2. Upload each new installer, then verify its actual download bytes and SHA-256.
3. Update the public manifest and deploy the new download choices.

Never reuse an installer filename for different bytes. Existing allowlist entries are retained so previously shared links continue to work.

## Installer API

`PUT /__admin/installers/<allowlisted-filename>` requires `Authorization: Bearer <INSTALLER_UPLOAD_TOKEN>`, the exact `Content-Length`, and a body whose SHA-256 matches the allowlist. R2 validates the digest before committing. Existing objects return `409`; uploads never overwrite them. Add the owner's Sites bypass header when uploading to an owner-private deployment. Keep credentials in session memory and pass them through hidden stdin, never arguments, files, or output.

`GET` and `HEAD /installers/<filename>` stream R2 directly. Responses include content length, an attachment filename, SHA-256, an immutable ETag, and resumable byte-range support. They do not redirect to an upstream host. The one-time migration seeding route is disabled in production builds.

`node apps/website/scripts/check-sites.mjs` accepts `{origin,bypass}` through hidden stdin to verify the deployed routes, accessibility, OS chooser, R2 headers and range downloads, and mobile layout. Omit `bypass` for a public deployment. It writes screenshots into the ignored root `.tools/` folder.
