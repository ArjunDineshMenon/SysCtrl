import { defineConfig } from 'astro/config';
import { copyDonationAsset } from './scripts/donation-assets.mjs';
import { copyFile } from 'node:fs/promises';
const base = process.env.SITE_BASE_PATH || '/';
export default defineConfig({
  site: process.env.SITE_URL || undefined,
  base,
  output: 'static',
  trailingSlash: 'always',
  build: { inlineStylesheets: 'never' },
  vite: { build: { assetsInlineLimit: 0 } },
  integrations: [{
    name: 'sysctrl-shared-donation-asset',
    hooks: {
      'astro:build:done': async ({ dir }) => {
        await copyDonationAsset({
        productUrl: new URL('../public/product.json', import.meta.url),
        publicUrl: new URL('../public/', import.meta.url),
        outputUrl: dir,
        });
        await copyFile(new URL('../public/releases.json', import.meta.url), new URL('releases.json', dir));
      },
    },
  }],
});
