import { readFileSync, writeFileSync } from 'node:fs';
import { validateRelease } from './release-manifest.mjs';
const product = JSON.parse(readFileSync('public/product.json', 'utf8'));
const repository = new URL(product.repository_url).pathname.slice(1);
const response = await fetch(`https://api.github.com/repos/${repository}/releases?per_page=30`, {
  headers: { Accept: 'application/vnd.github+json', ...(process.env.GH_TOKEN ? { Authorization: `Bearer ${process.env.GH_TOKEN}` } : {}) },
});
if (!response.ok) throw new Error(`Release lookup failed (${response.status}); keeping unverified links off the website`);
const releases = await response.json();
const release = releases.filter(r => !r.draft && r.assets.some(a => a.name === 'releases.json')).sort((a, b) => Date.parse(b.published_at) - Date.parse(a.published_at))[0];
if (!release) { console.log('No public installer release yet; download choices remain unavailable'); process.exit(0); }
const result = await fetch(release.assets.find(a => a.name === 'releases.json').browser_download_url);
if (!result.ok) throw new Error(`Release manifest download failed (${result.status})`);
const manifest = await result.json();
validateRelease(manifest, product.repository_url);
if (manifest.notes_url !== release.html_url) throw new Error('Manifest belongs to a different release');
for (const download of manifest.downloads) {
  const asset = release.assets.find(a => a.browser_download_url === download.url);
  if (!asset || asset.size !== download.size_bytes || (asset.digest && asset.digest !== `sha256:${download.sha256}`)) throw new Error('Manifest does not match published installer metadata');
}
writeFileSync('public/releases.json', `${JSON.stringify(manifest, null, 2)}\n`);
console.log(`Verified ${manifest.downloads.length} public installers for ${manifest.version}`);
