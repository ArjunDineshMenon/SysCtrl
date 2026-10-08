import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { isDeepStrictEqual } from 'node:util';
import { validateRelease } from './release-manifest.mjs';
const product = JSON.parse(readFileSync(new URL('../public/product.json', import.meta.url), 'utf8'));
const manifestResponse = await fetch(new URL('releases.json', product.website_url), { redirect: 'error', signal: AbortSignal.timeout(60000) });
if (!manifestResponse.ok) throw new Error(`Published manifest unavailable (${manifestResponse.status})`);
const manifest = await manifestResponse.json();
const intendedManifest = JSON.parse(readFileSync(new URL('../public/releases.json', import.meta.url), 'utf8'));
if (!isDeepStrictEqual(manifest, intendedManifest)) throw new Error('The live release differs from the intended manifest; publish the verified installer mirror and Site before updating the other website.');
validateRelease(manifest, product.download_base_url);
if (manifest.notes_url !== new URL('changelog/', product.website_url).href) throw new Error('Manifest release notes must use the product website');
for (const asset of [...manifest.downloads].sort((a, b) => a.size_bytes - b.size_bytes)) {
  console.log(`Checking public download: ${asset.platform}/${asset.arch}/${asset.format}`);
  for (let attempt = 1; attempt <= 3; attempt++) {
    let actual;
    try {
      const response = await fetch(asset.url, { redirect: 'error', signal: AbortSignal.timeout(180000) });
      if (!response.ok || !response.body) throw new Error(`Installer download failed (${response.status}): ${asset.platform}`);
      const hash = createHash('sha256'); let size = 0;
      for await (const chunk of response.body) { hash.update(chunk); size += chunk.length; }
      actual = { hash: hash.digest('hex'), size };
    } catch (error) {
      if (attempt === 3) throw error;
      console.warn(`Download connection failed on attempt ${attempt}; retrying`);
      await new Promise(resolve => setTimeout(resolve, attempt * 5000));
      continue;
    }
    if (actual.hash !== asset.sha256 || actual.size !== asset.size_bytes) throw new Error(`Downloaded installer failed verification: ${asset.platform}/${asset.format}`);
    console.log(`Verified public download: ${asset.platform}/${asset.arch}/${asset.format}, ${actual.size} bytes, SHA-256 matches`);
    break;
  }
}
if (!manifest.downloads.length) throw new Error('No published installers');
console.log(`Verified ${manifest.downloads.length} installers for ${manifest.version}. Integrity checks do not replace signing or installation testing.`);
