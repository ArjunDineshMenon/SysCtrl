import { execFileSync } from 'node:child_process';
import { copyFile, mkdir } from 'node:fs/promises';
import { existsSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { copyDonationAsset } from './donation-assets.mjs';
import { externalizeInlineCsp } from '../../../scripts/postbuild-csp.mjs';

const websiteDir = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const rootDir = resolve(websiteDir, '../..');
const outDir = join(websiteDir, 'out');
const basePath = process.env.SITE_BASE_PATH || '/';

function bin(name) {
  return [
    join(websiteDir, 'node_modules/.bin', name),
    join(rootDir, 'node_modules/.bin', name),
  ].find(existsSync);
}

execFileSync(process.execPath, [join(websiteDir, 'scripts/sync-assets.mjs')], { cwd: websiteDir, stdio: 'inherit' });

const tscBin = bin('tsc');
const nextBin = bin('next');
if (!tscBin || !nextBin) throw new Error('Install website dependencies first');

execFileSync(tscBin, ['--noEmit'], { cwd: websiteDir, stdio: 'inherit' });
execFileSync(nextBin, ['build'], { cwd: websiteDir, env: { ...process.env, SITE_BASE_PATH: basePath }, stdio: 'inherit' });

const csp = externalizeInlineCsp({ outDir, basePath, forbidInlineStyles: true });
console.log(`Website CSP externalizer processed ${csp.htmlFiles} HTML files (${csp.extractedScripts} scripts, ${csp.extractedStyles} styles).`);

await mkdir(outDir, { recursive: true });
await copyDonationAsset({
  productUrl: new URL('../../../public/product.json', import.meta.url),
  publicUrl: new URL('../../../public/', import.meta.url),
  outputUrl: pathToFileURL(`${outDir}/`),
});
await copyFile(join(rootDir, 'public/releases.json'), join(outDir, 'releases.json'));
