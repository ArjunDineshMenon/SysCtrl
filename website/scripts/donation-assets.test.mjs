import assert from 'node:assert/strict';
import { test } from 'node:test';
import { mkdtemp, mkdir, readFile, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { copyDonationAsset } from './donation-assets.mjs';

test('a configured shared QR is included in the static build with the same bytes', async () => {
  const directory = pathToFileURL(`${await mkdtemp(join(tmpdir(), 'sysctrl-donation-'))}/`);
  const publicUrl = new URL('public/', directory);
  const outputUrl = new URL('dist/', directory);
  const productUrl = new URL('product.json', directory);
  await mkdir(new URL('donations/', publicUrl), { recursive: true });
  const bytes = new Uint8Array([137, 80, 78, 71, 13, 10, 26, 10]);
  await writeFile(new URL('donations/gpay.png', publicUrl), bytes);
  await writeFile(productUrl, JSON.stringify({ donation_qr: { image_path: '/donations/gpay.png' } }));
  await copyDonationAsset({ productUrl, publicUrl, outputUrl });
  assert.deepEqual(new Uint8Array(await readFile(new URL('donations/gpay.png', outputUrl))), bytes);
  await writeFile(productUrl, JSON.stringify({ donation_qr: { image_path: '/donations/../../private.png' } }));
  await assert.rejects(copyDonationAsset({ productUrl, publicUrl, outputUrl }), /local image/);
});
