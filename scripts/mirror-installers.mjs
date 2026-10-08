// Run after deploying the immutable installer allowlist, before switching the
// public release manifest. The upload secret is read once from hidden stdin.
import { readFileSync, createReadStream, realpathSync, statSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { resolve, basename, sep } from 'node:path';
import { validateRelease } from './release-manifest.mjs';
import { releaseSource } from './release-source.mjs';

const [manifestPath, directory] = process.argv.slice(2);
if (!manifestPath || !directory) throw new Error('Usage: node scripts/mirror-installers.mjs <private-manifest.json> <installer-directory>');
const product = JSON.parse(readFileSync('public/product.json', 'utf8'));
const manifest = JSON.parse(readFileSync(manifestPath, 'utf8'));
validateRelease(manifest, releaseSource().repositoryUrl);
const root = realpathSync(directory);
const origin = new URL(product.website_url);
if (origin.protocol !== 'https:' || origin.username || origin.password || origin.search || origin.hash) throw new Error('Invalid Site origin');
const files = manifest.downloads.map(asset => {
  const filename = decodeURIComponent(new URL(asset.url).pathname.split('/').pop());
  if (filename !== basename(filename) || /[\\/]/.test(filename)) throw new Error('Invalid installer filename');
  const path = realpathSync(resolve(root, filename));
  if (!path.startsWith(root + sep) || statSync(path).size !== asset.size_bytes) throw new Error('Local installer size or location mismatch');
  const hash = createHash('sha256').update(readFileSync(path)).digest('hex');
  if (hash !== asset.sha256) throw new Error('Local installer checksum mismatch');
  return { ...asset, filename, path };
});
let token = await new Promise((resolveInput, reject) => {
  let value = ''; const terminal = process.stdin.isTTY;
  const finish = error => {
    process.stdin.removeListener('data', onData); process.stdin.removeListener('end', onEnd);
    if (terminal) process.stdin.setRawMode(false); process.stdin.pause();
    error ? reject(error) : resolveInput(value.trim());
  };
  const onData = chunk => {
    value += chunk;
    if (value.includes('\u0003') || value.length > 1024) finish(new Error('Upload input cancelled or too large'));
    else if (/[\r\n]/.test(value)) finish();
  };
  const onEnd = () => finish();
  if (terminal) { process.stdin.setRawMode(true); process.stderr.write('Ready for installer upload token on stdin (input is hidden).\n'); }
  process.stdin.setEncoding('utf8'); process.stdin.on('data', onData); process.stdin.once('end', onEnd); process.stdin.resume();
});
if (!/^[a-f0-9]{64}$/.test(token)) throw new Error('Invalid upload token');
try {
  for (const asset of files) {
    const url = new URL(`/installers/${asset.filename}`, origin);
    const exists = async () => {
      const response = await fetch(url, { method:'HEAD', redirect:'error', signal:AbortSignal.timeout(30000) });
      if (response.status === 404) return false;
      if (!response.ok || Number(response.headers.get('content-length')) !== asset.size_bytes || response.headers.get('x-content-sha256') !== asset.sha256) throw new Error('Existing installer metadata mismatch');
      return true;
    };
    if (!await exists()) {
      let uploaded = false;
      for (let attempt=1; attempt<=3 && !uploaded; attempt++) {
        try {
          const response = await fetch(new URL(`/__admin/installers/${asset.filename}`, origin), {
            method:'PUT', redirect:'error', duplex:'half', body:createReadStream(asset.path),
            headers:{Authorization:`Bearer ${token}`, 'Content-Length':String(asset.size_bytes), 'Content-Type':'application/octet-stream'},
            signal:AbortSignal.timeout(300000),
          });
          if (response.status !== 201 && response.status !== 409) throw new Error(`Upload rejected (${response.status})`);
          uploaded = await exists();
        } catch (error) {
          if (await exists()) uploaded = true;
          else if (attempt===3) throw error;
          else console.log(`Retrying ${asset.filename} after an incomplete transfer.`);
        }
      }
    }
    let downloaded;
    for (let attempt=1; attempt<=3; attempt++) {
      try {
        const response = await fetch(url, {redirect:'error',signal:AbortSignal.timeout(300000)});
        if (!response.ok || !response.body) throw new Error('Public download unavailable after upload');
        const hash = createHash('sha256'); let size = 0;
        for await (const chunk of response.body) { hash.update(chunk); size+=chunk.length; }
        downloaded = { size, sha256: hash.digest('hex') };
        break;
      } catch (error) {
        if (attempt===3) throw error;
        console.log(`Retrying public verification for ${asset.filename} after an interrupted download.`);
      }
    }
    if (downloaded.size !== asset.size_bytes || downloaded.sha256 !== asset.sha256) throw new Error('Public installer bytes failed integrity verification');
    console.log(`Verified public installer: ${asset.filename} (${downloaded.size} bytes).`);
  }
} finally { token = undefined; }
