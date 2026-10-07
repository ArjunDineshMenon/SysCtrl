import { test } from 'node:test';
import assert from 'node:assert/strict';
import { artifactMetadata, validateRelease, makeManifest } from './release-manifest.mjs';
const repo = 'https://github.com/ArjunDineshMenon/SysCtrl';
const sample = () => ({ schema_version: 1, channel: 'beta', version: '0.3.0', published_at: '2026-10-07T00:00:00Z', downloads: [{ ...artifactMetadata('SysCtrl_0.3.0_x64-setup.exe'), url: `${repo}/releases/download/v0.3.0-beta.1/SysCtrl_0.3.0_x64-setup.exe`, sha256: 'a'.repeat(64), size_bytes: 100 }] });
test('maps architecture and package formats explicitly', () => {
  assert.equal(artifactMetadata('SysCtrl_0.3.0_universal.dmg').arch, 'universal');
  assert.equal(artifactMetadata('SysCtrl_0.3.0_amd64.deb').platform, 'linux');
  assert.equal(artifactMetadata('SysCtrl_0.3.0_amd64.AppImage').format, 'AppImage');
  assert.equal(artifactMetadata('SysCtrl_0.3.0_arm64-setup.exe'), null);
  assert.equal(artifactMetadata('random.exe'), null);
});
test('rejects external downloads and incomplete metadata', () => {
  assert.doesNotThrow(() => validateRelease(sample(), repo));
  const external = sample(); external.downloads[0].url = 'https://example.com/installer.exe';
  assert.throws(() => validateRelease(external, repo));
  const empty = sample(); empty.downloads[0].sha256 = '';
  assert.throws(() => validateRelease(empty, repo));
});
test('rejects ambiguous duplicate OS/architecture downloads', () => {
  const duplicate = sample(); duplicate.downloads.push({ ...duplicate.downloads[0] });
  assert.throws(() => validateRelease(duplicate, repo));
});
test('rejects mismatched tag, stale installer versions, and platform labels', () => {
  const options = { repositoryUrl: repo, tag: 'v0.2.0-beta.1', version: '0.3.0', publishedAt: new Date().toISOString() };
  assert.throws(() => makeManifest([], options), /match the application version/);
  assert.throws(() => makeManifest(['SysCtrl_0.2.0_x64-setup.exe'], { ...options, tag: 'v0.3.0-beta.1' }), /match the application version/);
  const wrong = sample(); wrong.downloads[0].platform = 'macos';
  assert.throws(() => validateRelease(wrong, repo), /Installer name/);
});
