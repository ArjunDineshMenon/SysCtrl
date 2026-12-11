import { createHash } from 'node:crypto';
import { mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

function collectHtmlFiles(dir) {
  const results = [];
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const fullPath = join(dir, entry.name);
    if (entry.isDirectory()) results.push(...collectHtmlFiles(fullPath));
    else if (entry.isFile() && entry.name.endsWith('.html')) results.push(fullPath);
  }
  return results;
}

function stripNonce(attrs) {
  return attrs.replace(/\s+nonce\s*=\s*(?:"[^"]*"|'[^']*'|[^\s>]+)/gi, '');
}

function normalizePrefix(basePath) {
  if (!basePath || basePath === '/') return '';
  return `/${basePath.replace(/^\/+|\/+$/g, '')}`;
}

/**
 * Externalize inline <script> (and optionally inline <style>) blocks in static
 * Next.js HTML exports into content-hashed files under /_next/static/inline/.
 */
export function externalizeInlineCsp({ outDir, basePath = '/', forbidInlineStyles = false }) {
  const root = resolve(outDir);
  const prefix = normalizePrefix(basePath);
  const inlineDir = join(root, '_next', 'static', 'inline');
  mkdirSync(inlineDir, { recursive: true });

  const htmlFiles = collectHtmlFiles(root);
  let extractedScripts = 0;
  let extractedStyles = 0;

  for (const htmlFile of htmlFiles) {
    let html = readFileSync(htmlFile, 'utf8');
    let changed = false;

    html = html.replace(/<script\b([^>]*)>([\s\S]*?)<\/script>/gi, (full, rawAttrs, body) => {
      if (/\bsrc\s*=/i.test(rawAttrs)) return full;
      const trimmed = body.trim();
      const cleanedAttrs = stripNonce(rawAttrs).trim();
      const attrSuffix = cleanedAttrs ? ` ${cleanedAttrs}` : '';
      if (!trimmed) {
        changed = true;
        return '';
      }
      const hash = createHash('sha256').update(body, 'utf8').digest('hex').slice(0, 16);
      const filename = `${hash}.js`;
      writeFileSync(join(inlineDir, filename), body, 'utf8');
      extractedScripts++;
      changed = true;
      return `<script src="${prefix}/_next/static/inline/${filename}"${attrSuffix}></script>`;
    });

    if (forbidInlineStyles) {
      html = html.replace(/<style\b([^>]*)>([\s\S]*?)<\/style>/gi, (_full, _rawAttrs, body) => {
        const trimmed = body.trim();
        changed = true;
        if (!trimmed) return '';
        const hash = createHash('sha256').update(body, 'utf8').digest('hex').slice(0, 16);
        const filename = `${hash}.css`;
        writeFileSync(join(inlineDir, filename), body, 'utf8');
        extractedStyles++;
        return `<link rel="stylesheet" href="${prefix}/_next/static/inline/${filename}" />`;
      });
    }

    if (changed) writeFileSync(htmlFile, html, 'utf8');

    const verified = readFileSync(htmlFile, 'utf8');
    if (/<script\b(?![^>]*\bsrc=)[^>]*>/i.test(verified)) {
      throw new Error(`CSP verification failed: inline <script> still present in ${htmlFile}`);
    }
    if (/\son[a-z]+\s*=/i.test(verified)) {
      throw new Error(`CSP verification failed: inline event handler attribute present in ${htmlFile}`);
    }
    if (forbidInlineStyles) {
      if (/<style\b[^>]*>/i.test(verified)) {
        throw new Error(`CSP verification failed: inline <style> still present in ${htmlFile}`);
      }
      if (/\sstyle\s*=\s*(?:"[^"]*"|'[^']*')/i.test(verified)) {
        throw new Error(`CSP verification failed: inline style attribute present in ${htmlFile}`);
      }
    }
  }

  return { htmlFiles: htmlFiles.length, extractedScripts, extractedStyles };
}

function parseArgs(argv) {
  const options = { outDir: 'out', basePath: process.env.SITE_BASE_PATH || '/', forbidInlineStyles: false };
  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i];
    if (arg === '--dir' && argv[i + 1]) options.outDir = argv[++i];
    else if (arg === '--base-path' && argv[i + 1]) options.basePath = argv[++i];
    else if (arg === '--forbid-inline-styles') options.forbidInlineStyles = true;
  }
  return options;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const result = externalizeInlineCsp(parseArgs(process.argv.slice(2)));
  console.log(`CSP externalizer processed ${result.htmlFiles} HTML files (${result.extractedScripts} scripts, ${result.extractedStyles} styles).`);
}
