import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { createHandler } from './sites-worker-template.mjs';

const filename = 'SysCtrl_0.3.0_x64-setup.exe';
const bytes = new TextEncoder().encode('verified installer bytes');
const sha256 = createHash('sha256').update(bytes).digest('hex');
const token = 'test-only-upload-token-with-more-than-32-characters';
const handler = createHandler({ '/': { body: Buffer.from('<h1>SysCtrl</h1>').toString('base64'), content_type: 'text/html' } }, { [filename]: { size_bytes: bytes.length, sha256, content_type: 'application/octet-stream' } });
function bucket() {
  let stored;
  return {
    head: async () => stored ? { size: stored.length, customMetadata: { sha256 } } : null,
    put: async (_key, stream, options) => {
      const data = new Uint8Array(await new Response(stream).arrayBuffer());
      if (createHash('sha256').update(data).digest('hex') !== options.sha256) throw new Error('Checksum mismatch');
      stored = data; return { size: data.length };
    },
    get: async (_key, options) => ({ body: options?.range ? stored.slice(options.range.offset, options.range.offset + options.range.length) : stored }),
  };
}
const put = (content = bytes, auth = token) => new Request(`https://sysctrl.test/__admin/installers/${filename}`, { method: 'PUT', headers: { authorization: `Bearer ${auth}`, 'content-length': String(content.length) }, body: content });

test('installer uploads require authorization, allowlisting, length, and byte integrity', async () => {
  const env = { INSTALLER_UPLOAD_TOKEN: token, BUCKET: bucket() };
  assert.equal((await handler(put(bytes, 'wrong'), env)).status, 401);
  assert.equal((await handler(new Request('https://sysctrl.test/__admin/installers/unknown.exe', { method: 'PUT', headers: { authorization: `Bearer ${token}` }, body: bytes }), env)).status, 404);
  assert.equal((await handler(put(bytes.slice(0, -1)), env)).status, 400);
  const corrupt = bytes.slice(); corrupt[0] ^= 1;
  assert.equal((await handler(put(corrupt), env)).status, 422);
  assert.equal((await handler(put(), env)).status, 201);
  assert.equal((await handler(put(), env)).status, 409);
});

test('public downloads stream verified bytes and support resume, HEAD, and safe headers', async () => {
  const env = { INSTALLER_UPLOAD_TOKEN: token, BUCKET: bucket() };
  await handler(put(), env);
  const url = `https://sysctrl.test/installers/${filename}`;
  const full = await handler(new Request(url), env);
  assert.equal(full.status, 200); assert.deepEqual(new Uint8Array(await full.arrayBuffer()), bytes);
  assert.equal(full.headers.get('x-content-sha256'), sha256);
  assert.equal(full.headers.get('content-disposition'), `attachment; filename="${filename}"`);
  assert.equal(full.headers.get('location'), null);
  const partial = await handler(new Request(url, { headers: { range: 'bytes=2-5' } }), env);
  assert.equal(partial.status, 206); assert.deepEqual(new Uint8Array(await partial.arrayBuffer()), bytes.slice(2, 6));
  assert.equal(partial.headers.get('content-range'), `bytes 2-5/${bytes.length}`);
  assert.equal((await handler(new Request(url, { headers: { range: 'bytes=999-1000' } }), env)).status, 416);
  const head = await handler(new Request(url, { method: 'HEAD' }), env);
  assert.equal(head.headers.get('content-length'), String(bytes.length)); assert.equal(await head.text(), '');
  assert.equal((await handler(new Request('https://sysctrl.test/__admin/seed/anything', { method: 'POST' }), env)).status, 405);
});
