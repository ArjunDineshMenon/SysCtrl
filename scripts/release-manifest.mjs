import { createHash } from 'node:crypto';
import { readFileSync, statSync, readdirSync } from 'node:fs';
import { join, basename } from 'node:path';

export function validateRelease(release, downloadBase) {
  if (release.schema_version !== 1 || !['stable', 'beta'].includes(release.channel) || !Array.isArray(release.downloads)) throw new Error('Invalid release schema');
  const seen = new Set();
  for (const asset of release.downloads) {
    const prefix = downloadBase?.startsWith('https://github.com/') ? `${downloadBase}/releases/download/` : `${downloadBase?.replace(/\/$/, '')}/`;
    if (!release.version || !release.published_at || Number.isNaN(Date.parse(release.published_at)) || !asset.url?.startsWith(prefix) || !/^[a-f0-9]{64}$/.test(asset.sha256) || !asset.minimum_os || !Number.isSafeInteger(asset.size_bytes) || asset.size_bytes <= 0) throw new Error('Incomplete or untrusted release artifact metadata');
    if (!['linux', 'macos', 'windows'].includes(asset.platform) || !['x86_64', 'aarch64', 'universal'].includes(asset.arch) || !['exe', 'deb', 'AppImage', 'dmg'].includes(asset.format)) throw new Error('Unsupported release platform, architecture, or format');
    const filename = decodeURIComponent(new URL(asset.url).pathname.split('/').pop());
    const expected = artifactMetadata(filename);
    if (!expected || expected.platform !== asset.platform || expected.arch !== asset.arch || expected.format !== asset.format || installerVersion(filename) !== release.version) throw new Error('Installer name does not match its declared version/platform');
    const key = `${asset.platform}/${asset.arch}/${asset.format}`;
    if (seen.has(key)) throw new Error(`Duplicate download ${key}`);
    seen.add(key);
  }
}

export function artifactMetadata(name) {
  if (/^SysCtrl_[\d.]+_x64-setup\.exe$/i.test(name)) return { platform: 'windows', arch: 'x86_64', format: 'exe', minimum_os: 'Windows 10 (64-bit) or newer, with WebView2' };
  if (/^SysCtrl_[\d.]+_amd64\.deb$/i.test(name)) return { platform: 'linux', arch: 'x86_64', format: 'deb', minimum_os: 'Ubuntu 24.04 / Debian 13 or newer; WebKitGTK 4.1' };
  if (/^SysCtrl_[\d.]+_amd64\.AppImage$/i.test(name)) return { platform: 'linux', arch: 'x86_64', format: 'AppImage', minimum_os: 'Linux x86_64 with glibc 2.39 or newer (Ubuntu 24.04+) and FUSE' };
  if (/^SysCtrl_[\d.]+_(aarch64|x64|universal)\.dmg$/i.test(name)) {
    const suffix = name.match(/_(aarch64|x64|universal)\.dmg$/i)[1].toLowerCase();
    return { platform: 'macos', arch: suffix === 'x64' ? 'x86_64' : suffix, format: 'dmg', minimum_os: 'macOS 11 or newer; unsigned experimental build' };
  }
  return null;
}

export function collectArtifacts(directory) {
  return readdirSync(directory, { withFileTypes: true }).flatMap(entry => {
    const path = join(directory, entry.name);
    return entry.isDirectory() ? collectArtifacts(path) : entry.isFile() && artifactMetadata(entry.name) ? [path] : [];
  });
}

export function makeManifest(paths, { repositoryUrl, tag, version, publishedAt }) {
  if (!/^v\d+\.\d+\.\d+-beta\.\d+$/.test(tag)) throw new Error('Preview release tag must be vX.Y.Z-beta.N');
  if (tag.split('-beta.')[0] !== `v${version}` || paths.some(path => installerVersion(basename(path)) !== version)) throw new Error('Tag and every installer must match the application version');
  const release = {
    schema_version: 1, channel: 'beta', version, published_at: publishedAt,
    notes_url: `${repositoryUrl}/releases/tag/${tag}`,
    downloads: paths.map(path => ({ ...artifactMetadata(basename(path)),
      url: `${repositoryUrl}/releases/download/${tag}/${encodeURIComponent(basename(path))}`,
      sha256: createHash('sha256').update(readFileSync(path)).digest('hex'), size_bytes: statSync(path).size,
    })).sort((a, b) => `${a.platform}/${a.arch}/${a.format}`.localeCompare(`${b.platform}/${b.arch}/${b.format}`)),
  };
  if (!release.downloads.length) throw new Error('No installers were built');
  validateRelease(release, repositoryUrl);
  return release;
}

function installerVersion(name) { return name.match(/^SysCtrl_(\d+\.\d+\.\d+)_/i)?.[1]; }
