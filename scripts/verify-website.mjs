import { chromium, expect } from '@playwright/test';
import { PNG } from 'pngjs';
import jsQR from 'jsqr';
import { createHash } from 'node:crypto';
import { readFileSync, mkdirSync } from 'node:fs';
const product = JSON.parse(readFileSync(new URL('../public/product.json', import.meta.url), 'utf8'));
const expectedRelease = JSON.parse(readFileSync(new URL('../public/releases.json', import.meta.url), 'utf8'));
const origin = process.argv[2] || product.website_url;
if (!origin || !origin.endsWith('/') || new URL(origin).protocol !== 'https:') throw new Error('Use an HTTPS website base URL ending in a slash.');
const expected = '55f545024d1b85fc59b4881f1363626c877166768f6d1f4091fc841616f897c3';
const browser = await chromium.launch();
try {
  const page = await browser.newPage({acceptDownloads:true});
  const errors=[]; page.on('pageerror',e=>errors.push(e.message));
  for (const route of ['', 'downloads/','donate/','docs/','roadmap/','changelog/','privacy/','terms/','support/', 'pro/']) {
    const response=await page.goto(new URL(route,origin).href);
    expect(response.status()).toBe(200);
    expect(await page.locator('a[href*="github"]').count()).toBe(0);
    expect(await page.locator('body').innerText()).not.toMatch(/github|git clone/i);
    const [major, minor, patch] = expectedRelease.version.split('.').map(Number);
    if (major > 0 || minor >= 6) {
      if (route === 'docs/') await expect(page.getByRole('heading', {name:'Manage a Windows drive', exact:true})).toBeVisible();
      if (route === 'changelog/') await expect(page.getByRole('heading', {name:'New in 0.6: clearer Windows disk management', exact:true})).toBeVisible();
    }
    if (major > 0 || minor > 6 || minor === 6 && patch >= 1) {
      if (route === 'docs/') await expect(page.getByRole('heading', {name:'Resize with the partition popup', exact:true})).toBeVisible();
      if (route === 'changelog/') await expect(page.getByRole('heading', {name:'New in 0.6.1: a visual partition editor', exact:true})).toBeVisible();
    }
  }
  const screenshotDirectory = `.tools/live-site/${new URL(origin).hostname}`;
  mkdirSync(screenshotDirectory,{recursive:true});
  for (const width of [375,1440]) {
    await page.setViewportSize({width,height:1000});
    await page.goto(new URL('donate/',origin).href);
    const qr=page.getByRole('img',{name:'Donation QR code'});
    await expect(qr).toBeHidden();
    await page.getByRole('button',{name:'Show donation QR'}).click();
    await expect(qr).toBeVisible();
    await expect.poll(()=>qr.evaluate(img=>img.complete&&img.naturalWidth>0)).toBe(true);
    const buffer=await qr.screenshot(); const png=PNG.sync.read(buffer);
    const decoded=jsQR(new Uint8ClampedArray(png.data),png.width,png.height);
    expect(decoded).not.toBeNull();
    expect(createHash('sha256').update(Buffer.from(decoded.binaryData)).digest('hex')).toBe(expected);
    expect(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth)).toBe(true);
    await page.screenshot({path:`${screenshotDirectory}/donate-${width}.png`,fullPage:true});
    await page.getByRole('button',{name:'Hide donation QR'}).click();
    await expect(qr).toBeHidden();
  }
  const manifest=await (await fetch(new URL('releases.json',origin))).json();
  expect(manifest).toEqual(expectedRelease);
  await page.goto(new URL('downloads/',origin).href);
  for (const asset of manifest.downloads) {
    expect(await page.locator(`a[href="${asset.url}"]`).count()).toBe(1);
  }
  await expect(page.locator('[data-download-panel="windows"] .tag')).toContainText(manifest.version);
  for (const platform of ['Windows','Linux','macOS']) {
    await page.getByRole('button',{name:platform,exact:true}).click();
    await expect(page.getByRole('button',{name:platform,exact:true})).toHaveAttribute('aria-pressed','true');
  }
  await page.getByRole('button',{name:'Windows',exact:true}).click();
  const [download] = await Promise.all([page.waitForEvent('download'),page.getByRole('link',{name:/^Download exe/}).click()]);
  const file=await download.path(); const bytes=readFileSync(file);
  const asset=manifest.downloads.find(a=>a.platform==='windows');
  expect(bytes.length).toBe(asset.size_bytes);
  expect(createHash('sha256').update(bytes).digest('hex')).toBe(asset.sha256);
  expect(errors).toEqual([]);
  console.log(`Verified ${origin}: 10 pages, current ${manifest.version} manifest and all installer links, no repository links, desktop/mobile QR payload, OS chooser, and actual Windows download hash.`);
} finally { await browser.close(); }
