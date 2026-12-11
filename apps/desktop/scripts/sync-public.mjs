import { copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const desktopDir = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const rootDir = resolve(desktopDir, '../..');
const publicOut = join(desktopDir, 'public');

mkdirSync(publicOut, { recursive: true });
copyFileSync(join(rootDir, 'public/product.json'), join(publicOut, 'product.json'));
copyFileSync(join(rootDir, 'packages/shared/src/assets/favicon.svg'), join(publicOut, 'favicon.svg'));

const donationsSrc = join(rootDir, 'public/donations');
const donationsOut = join(publicOut, 'donations');
if (existsSync(donationsSrc)) {
  rmSync(donationsOut, { recursive: true, force: true });
  mkdirSync(donationsOut, { recursive: true });
  for (const entry of readdirSync(donationsSrc, { withFileTypes: true })) {
    if (entry.isFile()) copyFileSync(join(donationsSrc, entry.name), join(donationsOut, entry.name));
  }
}

const legalSrc = join(rootDir, 'public/legal/amd-tuning-terms.txt');
const legalOut = join(publicOut, 'legal');
mkdirSync(legalOut, { recursive: true });
copyFileSync(legalSrc, join(legalOut, 'amd-tuning-terms.txt'));

const termsText = readFileSync(legalSrc, 'utf8');
const legalTsDir = join(desktopDir, 'src/legal');
mkdirSync(legalTsDir, { recursive: true });
writeFileSync(
  join(legalTsDir, 'amdTuningTerms.ts'),
  `// Synced from public/legal/amd-tuning-terms.txt by scripts/sync-public.mjs\nexport const amdComponentTerms = ${JSON.stringify(termsText)};\n`,
  'utf8',
);
