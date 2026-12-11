// Artifact finalization can finish before the REST index used by deploy-pages
// exposes it. Confirm this run's exact uploaded artifact before deploying.
const { GITHUB_REPOSITORY: repository, GITHUB_RUN_ID: run, GH_TOKEN: token, PAGE_ARTIFACT_ID: id } = process.env;
if (!/^[\w.-]+\/[\w.-]+$/.test(repository || '') || !/^\d+$/.test(run || '') || !/^\d+$/.test(id || '') || !token) throw new Error('Missing Pages artifact verification context.');
const deadline = Date.now() + 120000;
for (;;) {
  const response = await fetch(`https://api.github.com/repos/${repository}/actions/runs/${run}/artifacts`, {
    headers: { Authorization: `Bearer ${token}`, Accept: 'application/vnd.github+json' },
    signal: AbortSignal.timeout(15000),
  });
  if (!response.ok) throw new Error(`Cannot verify uploaded website artifact (${response.status}).`);
  const result = await response.json();
  if (result.artifacts?.some(artifact => String(artifact.id) === id && artifact.name === 'github-pages' && !artifact.expired)) break;
  if (Date.now() >= deadline) throw new Error('Uploaded website artifact is not discoverable yet; current publication is preserved.');
  await new Promise(resolve => setTimeout(resolve, 5000));
}
console.log('The exact uploaded website artifact is discoverable and ready for deployment.');
