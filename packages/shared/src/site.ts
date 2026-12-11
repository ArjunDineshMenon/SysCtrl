import release from '../../../public/releases.json';

const [major, minor] = release.version.split('.').map(Number);
const patch = Number(release.version.split('.')[2]);

export const windowsToolsAvailable = release.downloads.length > 0 && (major > 0 || minor >= 4);
export const windowsStorageToolsAvailable = windowsToolsAvailable && (major > 0 || minor >= 6);
export const windowsPartitionEditorAvailable = windowsStorageToolsAvailable && (major > 0 || minor > 6 || minor === 6 && patch >= 1);

const rawBase = process.env.NEXT_PUBLIC_SITE_BASE_PATH || process.env.SITE_BASE_PATH || '/';
export const base = rawBase === '/' ? '' : rawBase.replace(/\/$/, '');
export const href = (path = '') => `${base}/${path.replace(/^\//, '')}`;
export const routeHref = (path = '') => `/${path.replace(/^\//, '')}`;

export const platformName = (value: string) => ({ windows: 'Windows', linux: 'Linux', macos: 'macOS' }[value] ?? value);
export const architectureName = (value: string) => ({ x86_64: 'Intel / AMD (64-bit)', x64: 'Intel / AMD (64-bit)', aarch64: 'ARM (64-bit)', arm64: 'Apple silicon / ARM (64-bit)', universal: 'Apple silicon + Intel' }[value] ?? value);

export function contactLink(value: unknown): string | null {
  if (typeof value !== 'string') return null;
  try {
    const url = new URL(value);
    if (!['https:', 'mailto:'].includes(url.protocol) || /(^|\.)(github\.com|github\.io|githubusercontent\.com)$/.test(url.hostname)) return null;
    return url.toString();
  } catch { return null; }
}
