import assert from 'node:assert/strict';
import { mkdirSync } from 'node:fs';
import { chromium } from '@playwright/test';
import AxeBuilder from '@axe-core/playwright';

console.log('Ready for private Site verification JSON on stdin (input is hidden).');
if (process.stdin.isTTY) process.stdin.setRawMode(true);
const input = await new Promise((resolve, reject) => {
  let text = '';
  process.stdin.setEncoding('utf8');
  const read = chunk => {
    text += chunk;
    if (text.includes('\u0003')) reject(new Error('Cancelled'));
    if (!/[\r\n]/.test(text)) return;
    process.stdin.off('data', read); process.stdin.pause();
    if (process.stdin.isTTY) process.stdin.setRawMode(false);
    try { resolve(JSON.parse(text.trim())); } catch { reject(new Error('Invalid credential input')); }
  };
  process.stdin.on('data', read); process.stdin.resume();
});
const origin = new URL(input.origin).origin;
assert.equal(new URL(origin).protocol, 'https:');
assert.ok(new URL(origin).hostname.endsWith('.chatgpt.site'));
const browser = await chromium.launch();
const context = await browser.newContext({ extraHTTPHeaders: input.bypass ? { 'OAI-Sites-Authorization': `Bearer ${input.bypass}` } : {} });
await context.route('**/*', route => new URL(route.request().url()).origin === origin ? route.continue() : route.abort());
const page = await context.newPage();
const errors = [];
page.on('pageerror', error => errors.push(error.message));
const routes = ['', 'downloads/', 'donate/', 'docs/', 'roadmap/', 'changelog/', 'privacy/', 'terms/', 'support/'];
try {
  for (const route of routes) {
    const response = await page.goto(`${origin}/${route}`);
    assert.equal(response.status(), 200, route);
    assert.equal(await page.locator('h1').count(), 1, route);
    assert.equal(await page.locator('link[rel="canonical"]').getAttribute('href'), `${origin}/${route}`, route);
    assert.doesNotMatch(await page.locator('body').innerText(), /github|open.source|git clone/i);
    assert.equal(await page.locator('a[href*="github.com"],a[href*="github.io"]').count(), 0);
    const result = await new AxeBuilder({ page }).analyze();
    assert.deepEqual(result.violations.filter(item => ['serious', 'critical'].includes(item.impact)), [], route);
  }
  await page.goto(`${origin}/downloads/`);
  const releaseResponse = await context.request.get(`${origin}/releases.json`);
  assert.equal(releaseResponse.status(), 200);
  const release = await releaseResponse.json();
  for (const [platform, label] of [['windows', 'Windows'], ['linux', 'Linux'], ['macos', 'macOS']]) {
    await page.getByRole('button', { name: label, exact: true }).click();
    const panel = page.locator(`[data-download-panel="${platform}"]`);
    assert.ok(await panel.isVisible());
    for (const artifact of release.downloads.filter(item => item.platform === platform)) {
      await panel.getByLabel('Your processor architecture').selectOption(artifact.arch);
      const link = panel.getByRole('link', { name: `Download ${artifact.format}`, exact: false });
      assert.equal(await link.getAttribute('href'), artifact.url);
      assert.ok(artifact.url.startsWith(`${origin}/installers/`));
      const response = await context.request.head(artifact.url);
      assert.equal(response.status(), 200);
      assert.equal(response.headers()['content-length'], String(artifact.size_bytes));
      assert.equal(response.headers()['x-content-sha256'], artifact.sha256);
      assert.ok(!response.headers().location);
      const range = await context.request.get(artifact.url, { headers: { range: 'bytes=0-31' } });
      assert.equal(range.status(), 206);
      assert.equal((await range.body()).length, 32);
    }
  }
  assert.equal((await context.request.post(`${origin}/__admin/seed/unused`)).status(), 405);
  assert.equal((await context.request.put(`${origin}/__admin/installers/unused`)).status(), 401);
  await page.setViewportSize({ width: 375, height: 812 });
  for (const route of ['', 'downloads/', 'donate/']) {
    await page.goto(`${origin}/${route}`);
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), route);
  }
  mkdirSync(new URL('../../.tools/', import.meta.url), { recursive: true });
  await page.screenshot({ path: new URL('../../.tools/sites-mobile.png', import.meta.url).pathname.replace(/^\/([A-Z]:)/, '$1'), fullPage: true });
  await page.setViewportSize({ width: 1440, height: 1000 });
  await page.goto(origin);
  await page.screenshot({ path: new URL('../../.tools/sites-desktop.png', import.meta.url).pathname.replace(/^\/([A-Z]:)/, '$1'), fullPage: true });
  assert.deepEqual(errors, []);
  console.log(JSON.stringify({ routes_verified: routes.length, downloads_verified: release.downloads.length, source_links: 0, browser_errors: 0, mobile_overflow: false, seed_route_disabled: true }));
} finally { await browser.close(); }
