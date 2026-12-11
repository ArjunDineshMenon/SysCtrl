import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, mkdirSync, writeFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, dirname, basename, resolve } from 'node:path';
import { execFileSync } from 'node:child_process';
import { assertTuningReleaseReady, requireTuningReleaseReady } from './tuning-release-gate.mjs';
import { artifactMetadata, validateRelease, makeManifest } from './release-manifest.mjs';
const repo = 'https://github.com/ArjunDineshMenon/SysCtrl';

test('tuning candidate cannot publish while vendor access and physical validation are blocked', () => {
  assert.throws(() => requireTuningReleaseReady('a'.repeat(40)), /Tuning release blocked/);
  assert.throws(() => assertTuningReleaseReady({}, 'a'.repeat(40)), /Invalid/);
  assert.throws(() => assertTuningReleaseReady({ schema_version: 1, status: 'approved', blockers: ['No hardware tests'] }, 'a'.repeat(40)), /blocked/);
});

test('release approval permits report-only commits but refuses changes to tested tuning source', () => {
  const dir = mkdtempSync(join(tmpdir(), 'sysctrl-release-gate-'));
  if (dirname(resolve(dir)) !== resolve(tmpdir()) || !basename(dir).startsWith('sysctrl-release-gate-')) throw new Error('Unexpected temporary test directory');
  const git = (...args) => execFileSync('git', args, { cwd: dir, encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] }).trim();
  try {
    git('init', '-q'); git('config', 'user.email', 'test@example.invalid'); git('config', 'user.name', 'Release gate test');
    mkdirSync(join(dir, 'apps/desktop'), { recursive: true }); writeFileSync(join(dir, 'apps/desktop', 'tuning.ts'), 'Test source'); git('add', '.'); git('commit', '-qm', 'Tested source');
    const source = git('rev-parse', 'HEAD'); mkdirSync(join(dir, 'docs')); writeFileSync(join(dir, 'docs', 'verification.md'), 'Dedicated physical test evidence. '.repeat(10)); git('add', '.'); git('commit', '-qm', 'Review record');
    const record = { schema_version: 1, status: 'approved', blockers: [], source_revision: source, verification_report: 'docs/verification.md' };
    assert.doesNotThrow(() => assertTuningReleaseReady(record, git('rev-parse', 'HEAD'), dir));
    assert.throws(() => assertTuningReleaseReady({ ...record, verification_report: '../outside.md' }, git('rev-parse', 'HEAD'), dir), /inside docs/);
    writeFileSync(join(dir, 'apps/desktop', 'tuning.ts'), 'Changed source'); git('add', '.'); git('commit', '-qm', 'Untested source');
    assert.throws(() => assertTuningReleaseReady(record, git('rev-parse', 'HEAD'), dir), /current application source/);
  } finally { rmSync(dir, { recursive: true, force: true }); }
});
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
