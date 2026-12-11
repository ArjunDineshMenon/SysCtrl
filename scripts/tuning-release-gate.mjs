import { readFileSync } from 'node:fs';
import { resolve, relative, isAbsolute } from 'node:path';
import { execFileSync } from 'node:child_process';

export function assertTuningReleaseReady(record, revision, root = process.cwd()) {
  if (record?.schema_version !== 1 || !Array.isArray(record.blockers)) throw new Error('Invalid tuning release-readiness record.');
  if (record.status !== 'approved' || record.blockers.length) throw new Error(`Tuning release blocked: ${record.blockers.join(' ') || 'Hardware and integration review is not approved.'}`);
  if (!/^[a-f0-9]{40}$/.test(revision ?? '') || !/^[a-f0-9]{40}$/.test(record.source_revision ?? '')) throw new Error('A tested source revision and publication revision are required.');
  if (typeof record.verification_report !== 'string') throw new Error('A reviewed physical tuning report is required.');
  const report = resolve(root, record.verification_report); const child = relative(resolve(root, 'docs'), report);
  if (isAbsolute(child) || child.startsWith('..') || !child.endsWith('.md')) throw new Error('Tuning verification report must be a Markdown file inside docs.');
  if (readFileSync(report, 'utf8').trim().length < 100) throw new Error('The tuning verification report is incomplete.');
  // Approval/report commits may change docs only. This avoids embedding a commit's own hash in itself.
  try { execFileSync('git', ['diff', '--quiet', record.source_revision, revision, '--', 'apps/desktop', 'packages/shared', 'src-tauri', 'scripts', 'public', 'tests', 'sysctl-helper', 'package.json', 'package-lock.json'], { cwd: root, stdio: 'ignore' }); }
  catch { throw new Error('Tuning validation does not cover the current application source, or the tested revision is unavailable.'); }
}

export function requireTuningReleaseReady(revision) {
  assertTuningReleaseReady(JSON.parse(readFileSync('docs/tuning-release-readiness.json', 'utf8')), revision);
}
