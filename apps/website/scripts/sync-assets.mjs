import { copyFileSync, mkdirSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const websiteDir = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const rootDir = resolve(websiteDir, '../..');
const publicOut = join(websiteDir, 'public');

mkdirSync(publicOut, { recursive: true });
copyFileSync(join(rootDir, 'packages/shared/src/assets/favicon.svg'), join(publicOut, 'favicon.svg'));
