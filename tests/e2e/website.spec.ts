import { test, expect } from '@playwright/test';
import AxeBuilder from '@axe-core/playwright';
import { readFileSync } from 'node:fs';

const release = JSON.parse(readFileSync(new URL('../../public/releases.json', import.meta.url), 'utf8')) as {
  version: string;
  channel: string;
  downloads: { platform: string; arch: string; format: string; url: string; sha256: string }[];
};
const product = JSON.parse(readFileSync(new URL('../../public/product.json', import.meta.url), 'utf8')) as {
  donation_qr?: { image_path: string } | null;
};
const routes = ['', 'downloads/', 'donate/', 'docs/', 'roadmap/', 'changelog/', 'privacy/', 'terms/', 'support/', 'pro/'];

test('Pro pricing stays visible while missing account configuration cannot request payment', async ({page}) => {
  await page.route('**/api/pro/config',route=>route.fulfill({json:{sign_in_available:false,checkout_available:false}}));
  await page.goto('pro/');
  await expect(page.getByText('Google sign-in is being set up.',{exact:false})).toBeVisible();
  await expect(page.getByRole('link',{name:'Continue with Google'})).toBeHidden();
  await expect(page.getByRole('button',{name:'Stripe checkout coming soon'})).toBeDisabled();
  await expect(page.getByText('US$0.50',{exact:true})).toBeVisible(); await expect(page.getByText('₹49',{exact:true})).toBeVisible();
});

test('every page loads accessibly without public source links', async ({ page }) => {
  const errors: string[] = [];
  page.on('pageerror', error => errors.push(error.message));
  for (const route of routes) {
    const response = await page.goto(route);
    expect(response?.status(), route).toBe(200);
    await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
    await expect(page.locator('link[rel="canonical"]')).toHaveAttribute('href', `https://sysctrl.arjundineshmenon1.chatgpt.site/${route}`);
    const accessibility = await new AxeBuilder({ page }).analyze();
    expect(accessibility.violations.filter(v => ['serious', 'critical'].includes(v.impact ?? '')), route).toEqual([]);
    for (const path of await page.locator('a[href^="/"]').evaluateAll(links => links.map(link => link.getAttribute('href')!))) {
      expect(path, `${route}: ${path}`).toMatch(/^\//);
    }
    expect(await page.locator('body').innerText()).not.toMatch(/github|open.source|git clone/i);
    await expect(page.locator('a[href*="github.com"],a[href*="github.io"]')).toHaveCount(0);
  }
  expect(errors).toEqual([]);
});

test('the operating system and architecture chooser only offers published artifacts', async ({ page }) => {
  await page.goto('downloads/');
  for (const [platform, label] of [['windows', 'Windows'], ['linux', 'Linux'], ['macos', 'macOS']]) {
    const choice = page.getByRole('button', { name: label, exact: true });
    await choice.click();
    await expect(choice).toHaveAttribute('aria-pressed', 'true');
    const panel = page.locator(`[data-download-panel="${platform}"]`);
    await expect(panel).toBeVisible();
    const artifacts = release.downloads.filter(d => d.platform === platform);
    if (artifacts.length === 0) {
      await expect(panel.getByText('No public build yet')).toBeVisible();
      await expect(panel.getByRole('link', { name: /^Download / })).toHaveCount(0);
    } else {
      if (release.channel !== 'stable') {
        await expect(panel.getByText('Unsigned development preview.')).toBeVisible();
        await expect(panel.getByText(/These installers are unsigned. macOS builds are not notarized./)).toBeVisible();
      }
      for (const arch of [...new Set(artifacts.map(d => d.arch))]) {
        await panel.getByLabel('Your processor architecture').selectOption(arch);
        const visible = panel.locator('.download-option:visible');
        await expect(visible).toHaveCount(artifacts.filter(d => d.arch === arch).length);
        for (const artifact of artifacts.filter(d => d.arch === arch)) {
          const option = visible.filter({ has: page.getByRole('link', { name: `Download ${artifact.format}`, exact: false }) });
          await expect(option.getByRole('link', { name: /^Download / })).toHaveAttribute('href', `https://sysctrl.arjundineshmenon1.chatgpt.site/installers/${new URL(artifact.url).pathname.split('/').pop()}`);
          await option.getByText('Verify this download').click();
          await expect(option.locator('code')).toHaveText(artifact.sha256);
        }
      }
    }
  }
  const [major, minor] = release.version.split('.').map(Number);
  if (major > 0 || minor >= 6) {
    await expect(page.getByText(/Windows adds (guided partition expansion checks|a popup partition editor)/)).toBeVisible();
    await expect(page.getByText(/Partition moving and OS-to-SSD migration are not available yet|Moving partitions and left-side resizing are recovery previews only/)).toBeVisible();
  } else {
    await expect(page.getByText(major > 0 || minor >= 4
      ? 'Windows includes supported NVIDIA power/clocks, compatible AMD voltage tuning, five draft profiles, and reviewed partitions. Linux adds supported NVIDIA controls. Fan writes, NVIDIA voltage curves, cloning, and recovery remain unavailable.'
      : 'Overclocking, undervolting, fan writes, and partition changes are not included in these builds. Core monitoring is free.')).toBeVisible();
  }
});

test('the home product preview and donation state are truthful', async ({ page }) => {
  const failures: string[] = [];
  page.on('response', response => { if (response.status() >= 400) failures.push(response.url()); });
  await page.goto('');
  const screenshot = page.getByRole('img', { name: /SysCtrl Home showing/ });
  await expect(screenshot).toBeVisible();
  expect(await screenshot.evaluate((img: HTMLImageElement) => img.complete && img.naturalWidth > 0)).toBeTruthy();
  await page.getByRole('link', { name: 'Find your download' }).click();
  await expect(page).toHaveURL(/\/downloads\/$/);
  await page.getByRole('link', { name: 'Support us' }).click();
  if (product.donation_qr?.image_path) {
    const image = page.getByRole('img', { name: 'Donation QR code' });
    await expect(image).toBeHidden();
    await expect(page.getByRole('button', { name: 'Show donation QR' })).toHaveAttribute('aria-expanded', 'false');
    await page.getByRole('button', { name: 'Show donation QR' }).click();
    await expect(image).toBeVisible();
    expect(await image.evaluate((img: HTMLImageElement) => img.complete && img.naturalWidth > 0)).toBeTruthy();
    await expect(page.getByText('Your payment app shows the recipient before you confirm. Check that information there before paying.')).toBeVisible();
    await expect(page.getByLabel('UPI ID')).toHaveCount(0);
    await page.getByRole('button', { name: 'Hide donation QR' }).click();
    await expect(image).toBeHidden();
  } else {
    await expect(page.getByText('The donation QR is on its way.')).toBeVisible();
  }
  await expect(page.getByRole('main').getByRole('link', { name: 'Help & feedback', exact: false })).toBeVisible();
  expect(failures).toEqual([]);
});

test('small screens retain usable navigation and have no horizontal overflow', async ({ page }) => {
  await page.setViewportSize({ width: 375, height: 812 });
  for (const route of ['', 'downloads/', 'donate/', 'docs/']) {
    await page.goto(route);
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), route).toBeTruthy();
    await expect(page.getByRole('navigation', { name: 'Main navigation' }).getByRole('link', { name: 'Download', exact: true })).toBeVisible();
    const accessibility = await new AxeBuilder({ page }).analyze();
    expect(accessibility.violations.filter(v => ['serious', 'critical'].includes(v.impact ?? '')), route).toEqual([]);
  }
  await page.getByRole('navigation', { name: 'Main navigation' }).getByRole('link', { name: 'Download', exact: true }).click();
  await expect(page.getByRole('button', { name: 'macOS', exact: true })).toBeVisible();
});
