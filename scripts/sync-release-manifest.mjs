import { readFileSync, writeFileSync } from 'node:fs';
import { validateRelease } from './release-manifest.mjs';
import { releaseSource } from './release-source.mjs';
const product = JSON.parse(readFileSync('public/product.json', 'utf8'));
const { repository, repositoryUrl } = releaseSource();
const response = await fetch(`https://api.github.com/repos/${repository}/releases?per_page=30`, {
  headers: { Accept: 'application/vnd.github+json', ...(process.env.GH_TOKEN ? { Authorization: `Bearer ${process.env.GH_TOKEN}` } : {}) },
});
if (!response.ok) throw new Error(`Release lookup failed (${response.status}); keeping unverified links off the website`);
const releases = await response.json();
const release = releases.filter(r => !r.draft && r.assets.some(a => a.name === 'releases.json')).sort((a, b) => Date.parse(b.published_at) - Date.parse(a.published_at))[0];
if (!release) { console.log('No public installer release yet; download choices remain unavailable'); process.exit(0); }
const manifestAsset = release.assets.find(a => a.name === 'releases.json');
const result = await fetch(manifestAsset.url, {
  headers: { Accept: 'application/octet-stream', ...(process.env.GH_TOKEN ? { Authorization: `Bearer ${process.env.GH_TOKEN}` } : {}) },
});
if (!result.ok) throw new Error(`Release manifest download failed (${result.status})`);
const manifest = await result.json();
validateRelease(manifest, repositoryUrl);
if (manifest.notes_url !== release.html_url) throw new Error('Manifest belongs to a different release');
for (const download of manifest.downloads) {
  const asset = release.assets.find(a => a.browser_download_url === download.url);
  if (!asset || asset.size !== download.size_bytes || (asset.digest && asset.digest !== `sha256:${download.sha256}`)) throw new Error('Manifest does not match published installer metadata');
}
const hosted = { ...manifest, notes_url: new URL('changelog/', product.website_url).href,
  downloads: manifest.downloads.map(asset => ({ ...asset, url: `${product.download_base_url.replace(/\/$/, '')}/${new URL(asset.url).pathname.split('/').pop()}` })) };
for (const asset of hosted.downloads) {
  const response = await fetch(asset.url, { method: 'HEAD', redirect: 'error', signal: AbortSignal.timeout(30000) });
  if (!response.ok || Number(response.headers.get('content-length')) !== asset.size_bytes || response.headers.get('x-content-sha256') !== asset.sha256) throw new Error('Mirror this release and verify its bytes before publishing new download links');
}
validateRelease(hosted, product.download_base_url);
writeFileSync('public/releases.json', `${JSON.stringify(hosted, null, 2)}\n`);
console.log(`Verified ${hosted.downloads.length} mirrored installers for ${manifest.version}`);
