// Render the website's original vector mark at native platform resolutions.
import { readFileSync, writeFileSync, copyFileSync, mkdirSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { resolve } from 'node:path';

const root = fileURLToPath(new URL('../', import.meta.url));
const source = resolve(root, 'packages/shared/src/assets/favicon.svg');
const output = resolve(root, '.tools/brand-icons');
const cli = resolve(root, 'node_modules/@tauri-apps/cli/tauri.js');
mkdirSync(output, { recursive: true });
execFileSync(process.execPath, [cli, 'icon', source, '--output', output], { cwd: root, stdio: 'inherit' });
execFileSync(process.execPath, [cli, 'icon', source, '--output', resolve(output, 'sizes'), '--png', '256', '--png', '512', '--png', '1024'], { cwd: root, stdio: 'inherit' });
for (const name of ['32x32.png', '128x128.png', '128x128@2x.png', 'icon.ico', 'icon.icns']) {
  copyFileSync(resolve(output, name), resolve(root, 'src-tauri/icons', name));
}
copyFileSync(source, resolve(root, 'src-tauri/icons/icon.svg'));
for (const directory of ['src-tauri/icons', 'icons']) {
  for (const size of [256, 512, 1024]) copyFileSync(resolve(output, `sizes/${size}x${size}.png`), resolve(root, directory, `icon-${size}.png`));
  copyFileSync(resolve(output, 'sizes/512x512.png'), resolve(root, directory, 'icon.png'));
}
writeFileSync(resolve(root, 'src-tauri/icons/icon.ico.b64'), readFileSync(resolve(output, 'icon.ico')).toString('base64') + '\n');
console.log('Desktop icons rendered from packages/shared/src/assets/favicon.svg.');
