import { execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { basename, resolve } from 'node:path';
import { collectArtifacts, makeManifest } from './release-manifest.mjs';
import { requireDiskReleaseReady } from './disk-release-gate.mjs';
const pkg = JSON.parse(readFileSync('package.json', 'utf8'));
const repository = process.env.GITHUB_REPOSITORY;
const commit = process.env.GITHUB_SHA;
const tag = process.env.RELEASE_TAG || `v${pkg.version}-beta.1`;
if (!repository || !commit) throw new Error('Release publication requires GitHub Actions repository and commit');
requireDiskReleaseReady(commit);
const files = collectArtifacts(resolve(process.argv[2] || 'release-artifacts'));
const manifest = makeManifest(files, { repositoryUrl: `https://github.com/${repository}`, tag, version: pkg.version, publishedAt: new Date().toISOString() });
for (const platform of ['windows', 'linux', 'macos']) {
  if (!manifest.downloads.some(asset => asset.platform === platform)) throw new Error(`Missing ${platform} installer; refusing incomplete publication`);
}
mkdirSync('release-metadata', { recursive: true });
writeFileSync('release-metadata/releases.json', `${JSON.stringify(manifest, null, 2)}\n`);
writeFileSync('release-metadata/SHA256SUMS', manifest.downloads.map(asset => `${asset.sha256}  ${decodeURIComponent(new URL(asset.url).pathname.split('/').pop())}`).join('\n') + '\n');
writeFileSync('release-metadata/NOTES.md', `SysCtrl ${pkg.version} public beta

Home, Activity, Storage, Settings and Support. Monitoring remains free. Tuning has been removed; Settings retains explicit restoration of saved CPU power policy and supported GPU driver defaults.

Windows Storage includes reviewed online partition tools and a saved pending-change planner. The standalone development worker can relocate supported GPT partitions in regular disk-image files. Batch writes to physical disks, NTFS filesystem relocation, recovery boot execution and OS migration are unavailable. The image tests use synthetic NTFS boot records and do not establish bootability or physical safety.

Paid activation remains unavailable. Check the validation report for this revision before publishing any capability claims. These beta installers are unsigned, and macOS builds are not notarized. Verify downloads against SHA256SUMS.
`);
const gh = (...args) => execFileSync('gh', args, { stdio: 'inherit' });
// Published release downloads are immutable; retries may only update the same draft.
let existing;
try { existing = JSON.parse(execFileSync('gh', ['release', 'view', tag, '--repo', repository, '--json', 'isDraft,targetCommitish'], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] })); } catch { /* First publication. */ }
if (existing && !existing.isDraft) throw new Error(`${tag} is already published; choose a new beta number`);
if (existing && existing.targetCommitish !== commit) throw new Error('Existing draft belongs to a different commit');
if (!existing) gh('release', 'create', tag, '--repo', repository, '--target', commit, '--draft', '--prerelease', '--title', `SysCtrl ${pkg.version} beta`, '--notes-file', 'release-metadata/NOTES.md');
gh('release', 'upload', tag, '--repo', repository, ...files, 'release-metadata/releases.json', 'release-metadata/SHA256SUMS', '--clobber');
gh('release', 'edit', tag, '--repo', repository, '--draft=false', '--prerelease', '--latest=false');
console.log(`Published ${tag}: ${files.map(path => basename(path)).join(', ')}`);
