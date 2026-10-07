export const base = import.meta.env.BASE_URL.replace(/\/$/, '');
export const href = (path = '') => `${base}/${path.replace(/^\//, '')}`;
export const platformName = (value: string) => ({ windows: 'Windows', linux: 'Linux', macos: 'macOS' }[value] ?? value);
export const architectureName = (value: string) => ({ x86_64: 'Intel / AMD (64-bit)', x64: 'Intel / AMD (64-bit)', aarch64: 'ARM (64-bit)', arm64: 'Apple silicon / ARM (64-bit)', universal: 'Apple silicon + Intel' }[value] ?? value);
