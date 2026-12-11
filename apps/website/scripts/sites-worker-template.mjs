const ASSETS = /*__ASSETS__*/{};
const INSTALLERS = /*__INSTALLERS__*/{};
const SEED_ENABLED = /*__SEED_ENABLED__*/false;
const PRO_ACCOUNT = /*__PRO_ACCOUNT__*/null;

const security = {
  'x-content-type-options': 'nosniff',
  'referrer-policy': 'no-referrer',
  'content-security-policy': "default-src 'self'; script-src 'self'; style-src 'self'; img-src 'self' data:; font-src 'self'; base-uri 'none'; frame-ancestors 'none'; object-src 'none'",
};
const reply = (message, status = 200, extra = {}) => new Response(message, { status, headers: { ...security, ...extra } });

async function authorized(request, secret) {
  const authorization = request.headers.get('authorization');
  if (typeof secret !== 'string' || secret.length < 32 || !authorization?.startsWith('Bearer ') || authorization.length > 256) return false;
  const encoder = new TextEncoder();
  const [expected, supplied] = await Promise.all([secret, authorization.slice(7)].map(value => crypto.subtle.digest('SHA-256', encoder.encode(value))));
  const left = new Uint8Array(expected); const right = new Uint8Array(supplied);
  let difference = 0;
  for (let i = 0; i < left.length; i++) difference |= left[i] ^ right[i];
  return difference === 0;
}

function byteRange(value, size) {
  if (!value) return null;
  const match = /^bytes=(\d*)-(\d*)$/.exec(value);
  if (!match || (!match[1] && !match[2])) return false;
  let start; let end;
  if (!match[1]) { const suffix = Number(match[2]); if (!Number.isSafeInteger(suffix) || suffix <= 0) return false; start = Math.max(0, size - suffix); end = size - 1; }
  else { start = Number(match[1]); end = match[2] ? Math.min(Number(match[2]), size - 1) : size - 1; }
  if (!Number.isSafeInteger(start) || !Number.isSafeInteger(end) || start < 0 || start >= size || end < start) return false;
  return { start, end, length: end - start + 1 };
}

export function createHandler(assets, installers) {
  return async function fetch(request, env) {
    let path;
    try { path = decodeURIComponent(new URL(request.url).pathname); } catch { return reply('Invalid path.', 400); }
    if (path.startsWith('/api/pro/')) return PRO_ACCOUNT ? PRO_ACCOUNT(request, env) : reply('Account services are not configured.', 503, { 'cache-control': 'no-store' });
    const upload = path.startsWith('/__admin/installers/');
    const seed = SEED_ENABLED && path.startsWith('/__admin/seed/');
    const download = path.startsWith('/installers/');
    if (upload || seed || download) {
      if ((upload || seed) && !await authorized(request, env.INSTALLER_UPLOAD_TOKEN)) return reply('Not authorized.', 401);
      const filename = path.slice(upload ? '/__admin/installers/'.length : seed ? '/__admin/seed/'.length : '/installers/'.length);
      const artifact = Object.hasOwn(installers, filename) ? installers[filename] : null;
      if (!artifact) return reply('File not found.', 404);
      if (!env.BUCKET) return reply('Downloads are temporarily unavailable.', 503);
      const key = `installers/${filename}`;
      if (upload || seed) {
        if (request.method !== (seed ? 'POST' : 'PUT')) return reply('Method not allowed.', 405, { allow: seed ? 'POST' : 'PUT' });
        if (seed && !artifact.source_url) return reply('File not found.', 404);
        if (!seed && (Number(request.headers.get('content-length')) !== artifact.size_bytes || !request.body)) return reply('Installer length does not match the release.', 400);
        if (await env.BUCKET.head(key)) return reply('This immutable installer already exists.', 409);
        try {
          const source = seed ? await globalThis.fetch(artifact.source_url, { redirect: 'follow' }) : null;
          if (source && (source.status !== 200 || Number(source.headers.get('content-length')) !== artifact.size_bytes || !source.body)) return reply('Installer source did not match release metadata.', 422);
          const result = await env.BUCKET.put(key, source ? source.body : request.body, {
            sha256: artifact.sha256,
            onlyIf: new Headers({ 'If-None-Match': '*' }),
            httpMetadata: { contentType: artifact.content_type, contentDisposition: `attachment; filename="${filename}"`, cacheControl: 'public, max-age=31536000, immutable' },
            customMetadata: { sha256: artifact.sha256 },
          });
          if (!result) return reply('This immutable installer already exists.', 409);
          return reply(JSON.stringify({ filename, size_bytes: result.size, sha256: artifact.sha256 }), 201, { 'content-type': 'application/json', 'cache-control': 'no-store' });
        } catch { return reply('Installer upload failed integrity validation or storage is unavailable.', 422); }
      }
      if (!['GET', 'HEAD'].includes(request.method)) return reply('Method not allowed.', 405, { allow: 'GET, HEAD' });
      const object = await env.BUCKET.head(key);
      if (!object || object.size !== artifact.size_bytes || object.customMetadata?.sha256 !== artifact.sha256) return reply('This download is not available yet.', 404);
      const etag = `"${artifact.sha256}"`;
      const headers = { ...security, 'content-type': artifact.content_type, 'content-disposition': `attachment; filename="${filename}"`, 'accept-ranges': 'bytes', etag, 'cache-control': 'public, max-age=31536000, immutable', 'x-content-sha256': artifact.sha256 };
      if (request.headers.get('if-none-match')?.split(',').map(value => value.trim()).includes(etag)) return new Response(null, { status: 304, headers });
      const range = request.headers.get('if-range') && request.headers.get('if-range') !== etag ? null : byteRange(request.headers.get('range'), artifact.size_bytes);
      if (range === false) return reply('Requested range is not available.', 416, { 'content-range': `bytes */${artifact.size_bytes}` });
      headers['content-length'] = String(range ? range.length : artifact.size_bytes);
      if (range) headers['content-range'] = `bytes ${range.start}-${range.end}/${artifact.size_bytes}`;
      if (request.method === 'HEAD') return new Response(null, { status: range ? 206 : 200, headers });
      const body = await env.BUCKET.get(key, range ? { range: { offset: range.start, length: range.length } } : undefined);
      if (!body?.body) return reply('Download temporarily unavailable.', 503);
      return new Response(body.body, { status: range ? 206 : 200, headers });
    }
    if (!['GET', 'HEAD'].includes(request.method)) return reply('Method not allowed.', 405, { allow: 'GET, HEAD' });
    let asset = Object.hasOwn(assets, path) ? assets[path] : null;
    if (!asset && !path.endsWith('/') && Object.hasOwn(assets, `${path}/`)) return new Response(null, { status: 308, headers: { ...security, location: `${path}/` } });
    if (!asset) return reply('Page not found.', 404);
    const bytes = Uint8Array.from(atob(asset.body), character => character.charCodeAt(0));
    return new Response(request.method === 'HEAD' ? null : bytes, { headers: { ...security, 'content-type': asset.content_type, 'content-length': String(bytes.length), 'cache-control': asset.content_type.startsWith('text/html') || path === '/releases.json' ? 'no-cache' : path.startsWith('/_next/static/') ? 'public, max-age=31536000, immutable' : 'public, max-age=3600' } });
  };
}

export default { fetch: createHandler(ASSETS, INSTALLERS) };
