import { readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';

console.log('Ready for private installer credentials on stdin (input is hidden).');
if (process.stdin.isTTY) process.stdin.setRawMode(true);
const input = await new Promise((resolve, reject) => {
  let text = '';
  process.stdin.setEncoding('utf8');
  const read = chunk => {
    text += chunk;
    if (text.includes('\u0003')) reject(new Error('Cancelled'));
    if (!/[\r\n]/.test(text)) return;
    process.stdin.off('data', read); process.stdin.pause();
    if (process.stdin.isTTY) process.stdin.setRawMode(false);
    try { resolve(JSON.parse(text.trim())); } catch { reject(new Error('Invalid credential input')); }
  };
  process.stdin.on('data', read); process.stdin.resume();
});
const origin = new URL(input.origin);
if (origin.protocol !== 'https:' || !origin.hostname.endsWith('.chatgpt.site')) throw new Error('Use the exact deployed Sites origin');
const headers = { 'OAI-Sites-Authorization': `Bearer ${input.bypass}`, authorization: `Bearer ${input.upload}` };
const release = JSON.parse(readFileSync(new URL('../../public/releases.json', import.meta.url), 'utf8'));
for (const artifact of release.downloads) {
  const filename = decodeURIComponent(new URL(artifact.url).pathname.split('/').pop());
  console.log(JSON.stringify({ filename, phase: 'seeding' }));
  const seeded = await fetch(new URL(`/__admin/seed/${filename}`, origin), { method: 'POST', headers, signal: AbortSignal.timeout(300_000) });
  if (![201, 409].includes(seeded.status)) throw new Error(`Seed ${filename}: ${seeded.status} ${await seeded.text()}`);
  console.log(JSON.stringify({ filename, phase: 'verifying', seed_status: seeded.status }));
  const response = await fetch(new URL(`/installers/${filename}`, origin), { headers: { 'OAI-Sites-Authorization': `Bearer ${input.bypass}` }, signal: AbortSignal.timeout(300_000) });
  if (!response.ok || !response.body) throw new Error(`Verify ${filename}: ${response.status}`);
  const hash = createHash('sha256'); let size = 0;
  for await (const chunk of response.body) { hash.update(chunk); size += chunk.length; }
  if (size !== artifact.size_bytes || hash.digest('hex') !== artifact.sha256) throw new Error(`Installer integrity mismatch: ${filename}`);
  console.log(JSON.stringify({ filename, seeded: seeded.status === 201, verified_sha256: artifact.sha256, size_bytes: size }));
}
