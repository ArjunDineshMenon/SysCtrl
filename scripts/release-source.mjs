// Build infrastructure only. Never copy repository metadata into public assets.
import { execFileSync } from 'node:child_process';
export function releaseSource() {
  let repository = process.env.GITHUB_REPOSITORY;
  if (!repository) {
    const remote = execFileSync('git', ['remote', 'get-url', 'origin'], { encoding: 'utf8' }).trim();
    const match = /^(?:https:\/\/github\.com\/|git@github\.com:)([a-zA-Z0-9_.-]+\/[a-zA-Z0-9_.-]+?)(?:\.git)?$/.exec(remote);
    repository = match?.[1];
  }
  if (!/^[a-zA-Z0-9_.-]+\/[a-zA-Z0-9_.-]+$/.test(repository ?? '')) throw new Error('Set a valid build repository in GITHUB_REPOSITORY');
  return { repository, repositoryUrl: `https://github.com/${repository}` };
}
