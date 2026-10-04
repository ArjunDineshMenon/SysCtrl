import { test, expect } from '@playwright/test';
import AxeBuilder from '@axe-core/playwright';
test('desktop preview navigates, filters, exports, and persists settings', async ({ page }) => {
  const errors: string[] = []; page.on('pageerror', error => errors.push(error.message));
  await page.goto('/?demo=1'); await expect(page.getByText('Synthetic sample data', { exact: false })).toBeVisible();
  await page.getByRole('button', { name: 'Processes', exact: true }).click(); await page.getByLabel('Search processes').fill('firefox');
  await expect(page.getByRole('cell', { name: 'firefox', exact: true })).toBeVisible(); await expect(page.getByRole('cell', { name: 'systemd', exact: true })).toHaveCount(0);
  const downloadEvent = page.waitForEvent('download'); await page.getByRole('button', { name: 'Export CSV' }).click(); expect((await downloadEvent).suggestedFilename()).toBe('sysctrl-processes.csv');
  await page.getByRole('button', { name: 'Hardware', exact: true }).click(); await expect(page.getByText('AMD Ryzen 7 7700X')).toBeVisible();
  await page.getByRole('button', { name: 'History', exact: true }).click(); await page.getByRole('button', { name: '1 hour', exact: true }).click(); await expect(page.getByRole('button', { name: '1 hour' })).toHaveAttribute('aria-pressed', 'true');
  await page.getByRole('button', { name: 'Alerts', exact: true }).click(); await page.getByLabel('CPU temperature', { exact: true }).fill('82'); await page.getByRole('button', { name: 'Save alerts' }).click(); await expect(page.getByText('Alert preferences saved')).toBeVisible();
  await page.getByRole('button', { name: 'Settings', exact: true }).click(); await page.getByLabel('Theme', { exact: true }).selectOption('dark'); await page.getByRole('button', { name: 'Save settings', exact: true }).click(); await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark');
  await page.reload(); await page.getByRole('button', { name: 'Settings', exact: true }).click(); await expect(page.getByLabel('Theme', { exact: true })).toHaveValue('dark');
  await page.getByRole('button', { name: 'Preview report' }).click(); await expect(page.getByText('Synthetic preview. No hardware information collected.', { exact: false })).toBeVisible();
  await page.evaluate(() => window.scrollTo(0, document.body.scrollHeight));
  await page.getByRole('button', { name: 'Overview', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'Your computer, at a glance.' })).toBeInViewport();
  expect(errors).toEqual([]);
});
test('ordinary browser never presents invented hardware readings', async ({ page }) => {
  await page.goto('/'); await expect(page.getByText('Hardware readings are available in the desktop app.', { exact: false })).toBeVisible();
  await expect(page.getByText('NVIDIA GeForce RTX 4070')).toHaveCount(0);
});
test('themes and all app pages have no serious accessibility violations', async ({ page }) => {
  await page.goto('/?demo=1');
  for (const name of ['Overview', 'Processes', 'Hardware', 'History', 'Alerts', 'Settings']) {
    await page.getByRole('button', { name, exact: true }).click();
    const results = await new AxeBuilder({ page }).analyze();
    expect(results.violations.filter(v => ['serious','critical'].includes(v.impact || '')), name).toEqual([]);
  }
  await page.getByLabel('Theme', { exact: true }).selectOption('dark'); await page.getByRole('button', { name: 'Save settings' }).click();
  for (const name of ['Overview', 'Processes', 'Hardware', 'History', 'Alerts', 'Settings']) {
    await page.getByRole('button', { name, exact: true }).click();
    const dark = await new AxeBuilder({ page }).analyze();
    expect(dark.violations.filter(v => ['serious','critical'].includes(v.impact || '')), `dark ${name}`).toEqual([]);
  }
});
test('small viewport has no horizontal page overflow', async ({ page }) => {
  await page.setViewportSize({ width: 680, height: 600 }); await page.goto('/?demo=1');
  for (const name of ['Overview', 'Processes', 'Hardware', 'History', 'Alerts', 'Settings']) {
    await page.getByRole('button', { name, exact: true }).click();
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), name).toBeTruthy();
  }
});
