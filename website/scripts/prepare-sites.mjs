import { readFileSync, readdirSync, mkdirSync, writeFileSync, existsSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { execFileSync } from 'node:child_process';

const website = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const root = resolve(website, '..');
const checkout = join(website, 'site-host');
const origin = process.env.SITE_URL;
const seeding = process.env.SITE_SEED_INSTALLERS === '1';
if (!origin || new URL(origin).protocol !== 'https:') throw new Error('Set SITE_URL to the returned Sites origin');
const astroCli = [join(website, 'node_modules/astro/bin/astro.mjs'), join(root, 'node_modules/astro/bin/astro.mjs')].find(existsSync);
if (!astroCli) throw new Error('Install website dependencies first');
execFileSync(process.execPath, [astroCli, 'build', '--root', website], { cwd: root, env: { ...process.env, SITE_BASE_PATH: '/', SITE_DOWNLOAD_ORIGIN: origin }, stdio: 'inherit' });

const types = { '.html': 'text/html; charset=utf-8', '.css': 'text/css; charset=utf-8', '.js': 'text/javascript; charset=utf-8', '.mjs': 'text/javascript; charset=utf-8', '.svg': 'image/svg+xml', '.png': 'image/png', '.webp': 'image/webp', '.jpg': 'image/jpeg', '.jpeg': 'image/jpeg', '.txt': 'text/plain; charset=utf-8', '.json': 'application/json; charset=utf-8' };
const assets = {};
function walk(directory, prefix = '') {
  for (const entry of readdirSync(directory, { withFileTypes: true })) {
    const path = join(directory, entry.name); const name = `${prefix}/${entry.name}`;
    if (entry.isDirectory()) walk(path, name);
    else if (entry.isFile() && !entry.name.startsWith('_headers')) {
      const bytes = readFileSync(path); const extension = `.${entry.name.split('.').pop()}`;
      if (['.html', '.css', '.js', '.mjs', '.json', '.txt'].includes(extension) && /github(?:usercontent)?\.(?:com|io)/i.test(bytes.toString('utf8'))) throw new Error(`Public asset still contains a source-host reference: ${name}`);
      if (extension === '.html' && /<script\b(?![^>]*\bsrc=)[^>]*>/i.test(bytes.toString('utf8'))) throw new Error(`Inline scripts conflict with the Site content security policy: ${name}`);
      assets[name.endsWith('/index.html') ? `${name.slice(0, -10)}` : name] = { content_type: types[extension] ?? 'application/octet-stream', body: bytes.toString('base64') };
    }
  }
}
walk(join(website, 'dist'));
const release = JSON.parse(readFileSync(join(root, 'public/releases.json'), 'utf8'));
const installerRelease = process.env.SITE_INSTALLER_MANIFEST
  ? JSON.parse(readFileSync(resolve(process.env.SITE_INSTALLER_MANIFEST), 'utf8'))
  : release;
const allowlistPath = join(checkout, 'installer-allowlist.json');
const installers = existsSync(allowlistPath) ? JSON.parse(readFileSync(allowlistPath, 'utf8')) : {};
for (const [filename, artifact] of Object.entries(installers)) {
  if (!/^SysCtrl_[\d.]+_[a-z0-9_-]+\.(?:exe|deb|AppImage|dmg)$/.test(filename) || !/^[a-f0-9]{64}$/.test(artifact.sha256) || !Number.isSafeInteger(artifact.size_bytes) || artifact.size_bytes <= 0) throw new Error('Invalid existing installer allowlist');
  if (!seeding) delete artifact.source_url;
}
for (const artifact of installerRelease.downloads) {
  const filename = decodeURIComponent(new URL(artifact.url).pathname.split('/').pop());
  if (!/^SysCtrl_[\d.]+_[a-z0-9_-]+\.(?:exe|deb|AppImage|dmg)$/.test(filename) || !/^[a-f0-9]{64}$/.test(artifact.sha256) || !Number.isSafeInteger(artifact.size_bytes) || artifact.size_bytes <= 0) throw new Error('Invalid installer allowlist');
  const existing = installers[filename];
  if (existing && (existing.sha256 !== artifact.sha256 || existing.size_bytes !== artifact.size_bytes)) throw new Error(`An immutable installer filename cannot be reused with different bytes: ${filename}`);
  installers[filename] = { sha256: artifact.sha256, size_bytes: artifact.size_bytes, content_type: artifact.format === 'dmg' ? 'application/x-apple-diskimage' : 'application/octet-stream' };
  if (seeding) {
    if (!/^https:\/\/github\.com\/[^/]+\/[^/]+\/releases\/download\//.test(artifact.url)) throw new Error('Seeding requires a fixed release asset allowlist');
    installers[filename].source_url = artifact.url;
  }
}
const hostedRelease = { ...release, notes_url: new URL('/changelog/', origin).toString(), downloads: release.downloads.map(artifact => ({ ...artifact, url: new URL(`/installers/${new URL(artifact.url).pathname.split('/').pop()}`, origin).toString() })) };
assets['/releases.json'] = { content_type: 'application/json; charset=utf-8', body: Buffer.from(JSON.stringify(hostedRelease, null, 2) + '\n').toString('base64') };
const source = readFileSync(join(website, 'scripts/sites-worker-template.mjs'), 'utf8').replace('/*__ASSETS__*/{}', JSON.stringify(assets)).replace('/*__INSTALLERS__*/{}', JSON.stringify(installers)).replace('/*__SEED_ENABLED__*/false', String(seeding));
const workerSource = source.replace('/*__PRO_ACCOUNT__*/null', '(' + readFileSync(join(website, 'scripts/pro-account.mjs'), 'utf8').replace('export default ', '') + ')');
mkdirSync(join(checkout, 'worker'), { recursive: true });
writeFileSync(join(checkout, 'worker/index.js'), workerSource);
writeFileSync(join(checkout, 'installer-allowlist.json'), JSON.stringify(installers, null, 2) + '\n');
console.log(`Prepared ${Object.keys(assets).length} static assets and ${Object.keys(installers).length} immutable installer entries for the private Sites checkout.`);
