import { test, expect, type Page } from '@playwright/test';
import AxeBuilder from '@axe-core/playwright';
async function navigate(page: Page, name: string) { await page.getByRole('navigation', { name: 'Main navigation' }).getByRole('button', { name, exact: true }).click(); }
async function activity(page: Page, name: string) { await navigate(page, 'Activity'); await page.getByRole('group', { name: 'Activity sections' }).getByRole('button', { name, exact: true }).click(); }

test('everyday workflows filter apps, export history, and persist preferences', async ({ page }) => {
  const errors: string[] = []; page.on('pageerror', error => errors.push(error.message));
  await page.goto('/?demo=1'); await expect(page.getByText('Synthetic sample data', { exact: false })).toBeVisible();
  await activity(page, 'Apps'); await page.getByLabel('Search processes').fill('firefox');
  await expect(page.getByRole('cell', { name: 'firefox', exact: true })).toBeVisible(); await expect(page.getByRole('cell', { name: 'systemd', exact: true })).toHaveCount(0);
  const downloadEvent = page.waitForEvent('download'); await page.getByRole('button', { name: 'Export CSV' }).click(); expect((await downloadEvent).suggestedFilename()).toBe('sysctrl-processes.csv');
  await activity(page, 'History'); await page.getByRole('button', { name: '1 hour', exact: true }).click(); await expect(page.getByRole('button', { name: '1 hour' })).toHaveAttribute('aria-pressed', 'true');
  await page.getByLabel('History readings').selectOption('network'); await expect(page.getByRole('heading', { name: /enp4s0.*Receiving/ })).toBeVisible();
  const historyExport = page.waitForEvent('download'); await page.getByRole('button', { name: 'Export CSV' }).click(); expect((await historyExport).suggestedFilename()).toBe('sysctrl-history.csv');
  await activity(page, 'Alerts'); await page.getByLabel('CPU temperature', { exact: true }).fill('82'); await page.getByRole('button', { name: 'Save alerts' }).click(); await expect(page.getByText('Alert preferences saved')).toBeVisible();
  await navigate(page, 'Settings'); await page.getByLabel('Theme', { exact: true }).selectOption('dark'); await page.getByRole('button', { name: 'Save settings', exact: true }).click(); await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark');
  await page.reload(); await navigate(page, 'Settings'); await expect(page.getByLabel('Theme', { exact: true })).toHaveValue('dark');
  await page.getByRole('button', { name: 'Preview report' }).click(); await expect(page.getByText('Synthetic preview. No hardware information collected.', { exact: false })).toBeVisible();
  await page.evaluate(() => window.scrollTo(0, document.body.scrollHeight)); await navigate(page, 'Home');
  await expect(page.getByRole('heading', { name: 'Your computer, at a glance.' })).toBeInViewport(); expect(errors).toEqual([]);
});
test('ending an app requires explicit confirmation and respects protected processes', async ({ page }) => {
  await page.goto('/?demo=1'); await activity(page, 'Apps'); await expect(page.getByRole('button', { name: 'End systemd (1)', exact: true })).toBeDisabled();
  await page.getByRole('button', { name: 'End firefox (3182)', exact: true }).click(); await expect(page.getByRole('dialog')).toBeVisible(); await expect(page.getByRole('button', { name: 'Cancel', exact: true })).toBeFocused();
  await page.getByRole('button', { name: 'Cancel', exact: true }).click(); await expect(page.getByRole('dialog')).toHaveCount(0); await expect(page.getByRole('cell', { name: 'firefox', exact: true })).toBeVisible();
  await page.getByRole('button', { name: 'End firefox (3182)', exact: true }).click(); await page.getByRole('dialog').getByRole('button', { name: 'End task', exact: true }).click();
  await expect(page.getByText('Demo mode cannot end real processes.', { exact: true })).toBeVisible(); await expect(page.getByRole('cell', { name: 'firefox', exact: true })).toBeVisible();
});
test('details stay out of the way and multiple graphics cards can be selected', async ({ page }) => {
  await page.goto('/?demo=1'); await expect(page.getByText('Core 1', { exact: true })).toHaveCount(0);
  await page.getByText('Processor cores', { exact: true }).click(); await expect(page.getByText('Core 16', { exact: true })).toBeVisible();
  await page.getByLabel('Graphics card', { exact: true }).selectOption('gpu:demo:integrated');
  await expect(page.locator('.home-metrics .metric-card').filter({ has: page.getByRole('heading', { name: 'Graphics', exact: true }) }).getByText('AMD Radeon Graphics', { exact: true })).toBeVisible();
  await page.getByText('About this computer', { exact: true }).click(); await expect(page.getByText('AMD Ryzen 7 7700X')).toBeVisible();
});
test('storage preview explains results and planned tools cannot change hardware', async ({ page }) => {
  await page.goto('/?demo=1'); await navigate(page, 'Storage'); await page.getByRole('button', { name: 'Preview scan' }).click();
  await expect(page.getByText('Scan complete', { exact: true })).toBeVisible(); await expect(page.getByText('Videos', { exact: true }).first()).toBeVisible();
  await page.getByRole('button', { name: 'Largest files' }).click(); await expect(page.getByText('holiday.mp4', { exact: true })).toBeVisible();
  await page.getByText('About these results', { exact: true }).click(); await expect(page.getByText('Nothing is deleted automatically.', { exact: false })).toBeVisible();
  await navigate(page, 'Home'); await navigate(page, 'Storage'); await expect(page.getByText('Scan complete', { exact: true })).toBeVisible();
  await navigate(page, 'Tuning'); await expect(page.getByText('Pro is not yet for sale.', { exact: false })).toBeVisible(); await expect(page.locator('input[type="range"]')).toHaveCount(0);
  await navigate(page, 'Support SysCtrl'); await expect(page.getByText('Donation details are being set up')).toBeVisible(); await expect(page.locator('.donation-qr')).toHaveCount(0);
});
test('ordinary browser never presents invented hardware readings', async ({ page }) => {
  await page.goto('/'); await expect(page.getByText('Hardware readings are available in the desktop app.', { exact: false })).toBeVisible(); await expect(page.getByText('NVIDIA GeForce RTX 4070')).toHaveCount(0);
});
for (const theme of ['light', 'dark']) test(`${theme} sections and expanded details have no serious accessibility violations`, async ({ page }) => {
  test.setTimeout(60000); await page.goto('/?demo=1'); await navigate(page, 'Settings'); await page.getByLabel('Theme', { exact: true }).selectOption(theme); await page.getByRole('button', { name: 'Save settings' }).click();
  async function check(name: string) { const result = await new AxeBuilder({ page }).analyze(); expect(result.violations.filter(v => ['serious','critical'].includes(v.impact || '')), `${theme} ${name}`).toEqual([]); }
  for (const name of ['Home', 'Activity', 'Storage', 'Tuning', 'Support SysCtrl', 'Settings']) { await navigate(page, name); await check(name); }
  for (const name of ['Apps', 'History', 'Alerts']) { await activity(page, name); await check(name); }
  await navigate(page, 'Home'); await page.getByText('Processor cores', { exact: true }).click(); await page.getByText('About this computer', { exact: true }).click(); await expect(page.getByText('AMD Ryzen 7 7700X')).toBeVisible(); await check('expanded Home');
  await navigate(page, 'Storage'); await page.getByRole('button', { name: 'Preview scan' }).click(); await expect(page.getByText('Scan complete', { exact: true })).toBeVisible(); await check('scan results');
});
test('small viewport has no horizontal page overflow', async ({ page }) => {
  await page.setViewportSize({ width: 680, height: 600 }); await page.goto('/?demo=1');
  for (const name of ['Home', 'Activity', 'Storage', 'Tuning', 'Support SysCtrl', 'Settings']) { await navigate(page, name); expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), name).toBeTruthy(); }
  await navigate(page, 'Home'); await page.getByText('Processor cores', { exact: true }).click(); await page.getByText('About this computer', { exact: true }).click(); await expect(page.getByText('AMD Ryzen 7 7700X')).toBeVisible(); expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), 'expanded Home').toBeTruthy();
});
