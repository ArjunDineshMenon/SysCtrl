import { execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { basename, resolve } from 'node:path';
import { collectArtifacts, makeManifest } from './release-manifest.mjs';
import { requireTuningReleaseReady } from './tuning-release-gate.mjs';
const pkg = JSON.parse(readFileSync('package.json', 'utf8'));
const repository = process.env.GITHUB_REPOSITORY;
const commit = process.env.GITHUB_SHA;
const tag = process.env.RELEASE_TAG || `v${pkg.version}-beta.1`;
if (!repository || !commit) throw new Error('Release publication requires GitHub Actions repository and commit');
requireTuningReleaseReady(commit);
const files = collectArtifacts(resolve(process.argv[2] || 'release-artifacts'));
const manifest = makeManifest(files, { repositoryUrl: `https://github.com/${repository}`, tag, version: pkg.version, publishedAt: new Date().toISOString() });
for (const platform of ['windows', 'linux', 'macos']) {
  if (!manifest.downloads.some(asset => asset.platform === platform)) throw new Error(`Missing ${platform} installer; refusing incomplete publication`);
}
mkdirSync('release-metadata', { recursive: true });
writeFileSync('release-metadata/releases.json', `${JSON.stringify(manifest, null, 2)}\n`);
writeFileSync('release-metadata/SHA256SUMS', manifest.downloads.map(asset => `${asset.sha256}  ${decodeURIComponent(new URL(asset.url).pathname.split('/').pop())}`).join('\n') + '\n');
writeFileSync('release-metadata/NOTES.md', `SysCtrl ${pkg.version} public beta\n\nA simpler desktop system monitor with Home, Activity, Storage, Tuning, Support, and Settings. Includes per-core CPU readings, bounded session history, alerts, process management, and a cancellable read-only folder space analyzer.\n\nWindows storage adds guided NTFS expansion/shrink checks, explanations for nonadjacent space, selectable disk maps, volume renaming without formatting, media-aware drive optimization, and online NTFS error scans without automatic repair or reboot. Existing reviewed NTFS resize, partition creation, formatting/deletion, and drive-letter changes remain available. All operations require a fresh preview and exact confirmation; protected/encrypted layouts are refused. Tuning is divided into Processor, Graphics and Profiles. Windows CPU frequency-policy caps preserve separate plugged-in/battery settings and can restore the saved original policy. Policy readback is distinct from actual clocks and stability. CPU voltage and overclocking have no licensed vendor integration. GPU clock and voltage writes remain gated pending dedicated physical validation; compatible NVIDIA power/reset controls remain experimental. Memory clock offset is removed from new requests and drafts; legacy reset remains supported. Five draft profiles never auto-apply. Donation buttons reveal the verified QR.\n\nThese installers are unsigned. Windows is the primary beta target; Linux and macOS monitoring are experimental and sensor coverage varies. macOS is not notarized. NVIDIA voltage curves, manual fan writes, nonadjacent partition moving/merging, Windows-to-SSD migration, cloning/recovery, paid licensing, and signed automatic updates are not available. GPU tuning still needs physical-hardware validation; no automatic startup profiles are applied. Back up data before using disk tools. No payment is required.\n\nDownload the installer for your OS and architecture and verify it against SHA256SUMS. Help and release information: https://sysctrl.arjundineshmenon1.chatgpt.site/support/\n`);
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
