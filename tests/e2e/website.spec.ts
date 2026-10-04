import { test, expect } from '@playwright/test';
import AxeBuilder from '@axe-core/playwright';
test('website routes render honest release and payment states', async ({ page }) => {
  const errors: string[] = []; page.on('pageerror', e => errors.push(e.message));
  for (const path of ['/', '/downloads/', '/donate/', '/docs/', '/roadmap/', '/changelog/', '/privacy/', '/terms/', '/support/']) {
    const response = await page.goto(`http://127.0.0.1:4321${path}`); expect(response?.status()).toBe(200);
    await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
    const results = await new AxeBuilder({ page }).analyze(); expect(results.violations.filter(v => ['serious','critical'].includes(v.impact || '')), path).toEqual([]);
  }
  await page.goto('http://127.0.0.1:4321/donate/'); await expect(page.getByText('Checkout is not active yet.')).toBeVisible();
  await page.goto('http://127.0.0.1:4321/downloads/'); await expect(page.getByText('Release validation pending')).toBeVisible(); expect(errors).toEqual([]);
});
test('home screenshot is available and navigation works', async ({ page }) => {
  await page.goto('http://127.0.0.1:4321/'); await expect(page.getByRole('img')).toBeVisible();
  expect(await page.getByRole('img').evaluate((img: HTMLImageElement) => img.complete && img.naturalWidth > 0)).toBeTruthy();
  await page.getByRole('link', { name: 'Get SysCtrl' }).click(); await expect(page).toHaveURL(/downloads/);
});
