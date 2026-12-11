import { createServer } from 'node:http';
import { existsSync, readFileSync, statSync } from 'node:fs';
import { dirname, extname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const websiteDir = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const outDir = join(websiteDir, 'out');

const types = {
  '.html': 'text/html; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.mjs': 'text/javascript; charset=utf-8',
  '.svg': 'image/svg+xml',
  '.png': 'image/png',
  '.webp': 'image/webp',
  '.jpg': 'image/jpeg',
  '.jpeg': 'image/jpeg',
  '.txt': 'text/plain; charset=utf-8',
  '.json': 'application/json; charset=utf-8',
};

let port = 4321;
const args = process.argv.slice(2);
for (let i = 0; i < args.length; i++) {
  if (args[i] === '--port' && args[i + 1]) port = Number(args[++i]);
}

const rawBase = process.env.SITE_BASE_PATH || '/';
const prefix = rawBase === '/' ? '' : `/${rawBase.replace(/^\/+|\/+$/g, '')}`;

const server = createServer((req, res) => {
  const urlPath = decodeURIComponent((req.url || '/').split('?')[0]);
  const relPath = prefix && urlPath.startsWith(prefix) ? urlPath.slice(prefix.length) || '/' : urlPath;
  const safeParts = relPath.split('/').filter(part => part && part !== '.' && part !== '..');
  let candidate = join(outDir, ...safeParts);

  if (existsSync(candidate) && statSync(candidate).isDirectory()) {
    if (!urlPath.endsWith('/')) {
      res.writeHead(308, { location: `${urlPath}/` });
      res.end();
      return;
    }
    candidate = join(candidate, 'index.html');
  }

  if (!existsSync(candidate) || !statSync(candidate).isFile()) {
    res.writeHead(404, { 'content-type': 'text/plain; charset=utf-8' });
    res.end('Not found');
    return;
  }

  const ext = extname(candidate);
  const body = readFileSync(candidate);
  res.writeHead(200, {
    'content-type': types[ext] ?? 'application/octet-stream',
    'content-length': String(body.length),
  });
  if (req.method !== 'HEAD') res.end(body);
  else res.end();
});

server.listen(port, '127.0.0.1', () => {
  console.log(`Website preview listening on http://127.0.0.1:${port}${prefix || '/'}`);
});
