import { chromium, expect } from '@playwright/test';
import { createServer } from 'node:net';
import { readFileSync } from 'node:fs';
const product = JSON.parse(readFileSync(new URL('../../public/product.json', import.meta.url), 'utf8'));
const browser = await chromium.connectOverCDP(process.env.SYSCTRL_CDP_URL || 'http://127.0.0.1:9223');
const page = browser.contexts()[0].pages().find(p => p.url().includes('1420') || p.url().includes('tauri.localhost'));
if (!page) throw new Error('Native SysCtrl webview not found');
await page.waitForSelector('#main-content');
const invoke = async (command, args) => {
  const result = await page.evaluate(({ command, args }) => window.__TAURI_INTERNALS__.invoke(command, args).then(value => ({ ok: true, value }), error => ({ ok: false, error })), { command, args });
  if (!result.ok) throw result.error;
  return result.value;
};
const original = await invoke('get_settings');
try {
  const capabilities = await invoke('get_capabilities');
  expect(capabilities.platform).toBe('windows');
  // Release builds require elevation; optional for developers attaching to a debug build.
  if (process.env.SYSCTRL_REQUIRE_ADMIN === '1') expect(capabilities.administrator).toBe(true);
  await expect.poll(async () => invoke('get_snapshot').then(s => s.cpu.usage_percent, () => null), { timeout: 15000 }).not.toBeNull();
  const snapshot = await invoke('get_snapshot');
  expect(snapshot.demo).toBe(false); expect(snapshot.cpu.usage_percent).not.toBeNull(); expect(snapshot.cpu.core_count).toBeGreaterThan(0);
  expect(snapshot.ram.total_mb).toBeGreaterThan(0); expect(snapshot.timestamp_ms).toBeGreaterThan(Date.now() - 5000);
  expect(snapshot.cpu.cores.length).toBe(snapshot.cpu.core_count);
  expect(snapshot.cpu.cores.some(core => core.usage_percent !== null)).toBe(true);
  expect(await invoke('get_storage_scan')).toBeNull();
  expect(await invoke('cancel_storage_scan', { scanId: 999999 })).toBe(false);
  const processes = await invoke('get_process_list'); expect(processes.length).toBeGreaterThan(0);
  expect(processes.every(p => typeof p.can_terminate === 'boolean' && typeof p.start_time === 'number')).toBe(true);
  const protectedApp = processes.find(p => p.name.toLowerCase() === 'sysctrl.exe');
  expect(protectedApp?.can_terminate).toBe(false);
  const protectedResult = await invoke('end_process', { pid: protectedApp.pid, startTime: protectedApp.start_time }).then(() => null, error => error);
  expect(protectedResult.code).toBe('protected_process');
  const host = await invoke('get_host_info'); const report = await invoke('get_diagnostic_report');
  expect(JSON.stringify(report)).not.toContain(host.hostname); expect(report.summary).not.toHaveProperty('disks'); expect(report.summary).not.toHaveProperty('networks');
  const configured = { ...original, metrics_enabled: true, metrics_port: 19184, theme: 'light', alerts: { ...original.alerts, cpu_temp_celsius: 84 } };
  await invoke('save_settings', { settings: configured }); expect((await invoke('get_settings')).alerts.cpu_temp_celsius).toBe(84);
  await page.waitForTimeout(1500); const response = await fetch('http://127.0.0.1:19184/metrics'); expect(response.status).toBe(200); const metrics = await response.text(); expect(metrics).toContain('sysctrl_cpu_usage_percent'); expect(metrics).toContain('sysctrl_ram_total_mb');
  const denied = await invoke('set_fan_speed', { deviceId: 'test', percent: 0 }).then(() => null, e => e);
  expect(denied.code).toBe('unsupported');
  const tuning = await invoke('get_tuning_status');
  expect(tuning.platform).toBe('windows'); expect(tuning.available).toBe(tuning.devices.length > 0);
  for (const device of tuning.devices) {
    expect(device.device_id).toMatch(/^(GPU-[a-f0-9-]+|AMD-[a-f0-9]+)$/i);
    expect(device.voltage_control).toBe(!!device.voltage); expect(device.fan_control).toBe(false);
    for (const range of [device.voltage, device.graphics_target].filter(Boolean)) {
      expect(Number.isInteger(range.current)).toBe(true); expect(range.min).toBeLessThanOrEqual(range.max); expect(range.step).toBeGreaterThan(0);
    }
    for (const range of [device.graphics_offset, device.memory_offset].filter(Boolean)) {
      expect(Number.isFinite(range.current_mhz)).toBe(true); expect(range.min_mhz).toBeLessThanOrEqual(range.max_mhz);
    }
    if (device.power) {
      expect(device.power.min_mw).toBeGreaterThan(0);
      expect(device.power.default_mw).toBeGreaterThanOrEqual(device.power.min_mw);
      expect(device.power.default_mw).toBeLessThanOrEqual(device.power.max_mw);
    }
  }
  // These are rejection tests only. Never acknowledge or submit a valid hardware change here.
  const noAck = await invoke('apply_gpu_tuning', { request: { device_id: tuning.devices[0]?.device_id ?? 'GPU-00000000', acknowledge_risk: false, action: { kind: 'reset_all' } } }).then(() => null, e => e);
  expect(noAck?.code).toBe(capabilities.administrator ? 'confirmation_required' : 'administrator_required');
  const malformedTuning = await invoke('apply_gpu_tuning', { request: { device_id: 'GPU-00000000', acknowledge_risk: false, action: { kind: 'arbitrary_command' } } }).then(() => null, e => e);
  expect(malformedTuning).not.toBeNull();
  const disks = await invoke('get_disk_inventory');
  expect(disks.supported).toBe(true); expect(disks.elevated).toBe(capabilities.administrator); expect(Array.isArray(disks.disks)).toBe(true);
  for (const disk of disks.disks) {
    expect(disk.id.length).toBeGreaterThan(0); expect(disk.size_bytes).toBeGreaterThan(0);
    expect(disk.partitions.every(p => p.size_bytes > 0 && p.offset_bytes >= 0)).toBe(true);
    expect(disk.unallocated_ranges.every(range => range.size_bytes > 0 && range.offset_bytes >= 0 && range.offset_bytes + range.size_bytes <= disk.size_bytes)).toBe(true);
  }
  const malformedDisk = await invoke('preview_disk_operation', { request: { disk_id: 'missing', operation: 'arbitrary_command' } }).then(() => null, e => e);
  expect(malformedDisk).not.toBeNull();
  // There is no valid pending plan with id zero. This cannot dispatch a storage write.
  const noDiskConfirmation = await invoke('apply_disk_operation', { planId: 0, confirmation: '' }).then(() => null, e => e);
  expect(noDiskConfirmation).not.toBeNull();
  const invalid = await invoke('export_file', { name: '../invalid.csv', contents: 'test' }).then(() => null, e => e); expect(invalid.code).toBe('invalid_export');
  const rejected = await invoke('save_settings', { settings: { ...configured, theme: 'invalid' } }).then(() => null, e => e); expect(rejected.code).toBe('invalid_settings'); expect((await invoke('get_settings')).theme).toBe('light');
  expect((await fetch('http://127.0.0.1:19184/missing')).status).toBe(404); expect((await fetch('http://127.0.0.1:19184/metrics', { method: 'POST' })).status).toBe(405);
  const occupied = createServer();
  await new Promise((resolve, reject) => occupied.once('error', reject).listen(19185, '127.0.0.1', resolve));
  try {
    await invoke('save_settings', { settings: { ...configured, metrics_port: 19185 } });
    await expect.poll(async () => (await invoke('get_capabilities')).metrics_status).toContain('Port unavailable');
    await invoke('save_settings', { settings: configured });
    await expect.poll(async () => (await invoke('get_capabilities')).metrics_status).toBe('http://127.0.0.1:19184/metrics');
  } finally { await new Promise(resolve => occupied.close(resolve)); }
  await page.getByRole('button', { name: 'Activity', exact: true }).click(); await expect(page.locator('tbody tr').first()).toBeVisible();
  await page.getByRole('button', { name: 'Storage', exact: true }).click(); await expect(page.getByRole('button', { name: 'Choose a folder', exact: true })).toBeVisible();
  await page.getByRole('button', { name: 'Disk management', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'Disk management', exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Refresh disks', exact: true })).toBeEnabled({ timeout: 60000 });
  if (disks.disks.length) await expect(page.getByLabel('Physical drive', { exact: true })).toBeVisible();
  await page.getByRole('button', { name: 'Tuning Pro', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'SysCtrl Pro', exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Refresh hardware', exact: true })).toBeEnabled();
  if (tuning.devices.length) await expect(page.getByRole('heading', { name: tuning.devices[0].name, exact: true }).first()).toBeVisible();
  else await expect(page.getByText('No compatible tuning device was detected.', { exact: false })).toBeVisible();
  await page.getByRole('button', { name: 'Support SysCtrl', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'A small contribution goes a long way.', exact: true })).toBeVisible();
  if (product.donation_qr) {
    const donate = page.getByRole('button', { name: 'Show donation QR', exact: true });
    await expect(page.locator('.donation-qr')).not.toBeVisible();
    await expect(donate).toHaveAttribute('aria-expanded', 'false'); await donate.click();
    await expect(page.locator('.donation-qr')).toBeVisible();
    const hide = page.getByRole('button', { name: 'Hide donation QR', exact: true });
    await expect(hide).toHaveAttribute('aria-expanded', 'true'); await hide.click();
    await expect(page.locator('.donation-qr')).not.toBeVisible();
  }
  else await expect(page.getByText('Donation details are being set up', { exact: true })).toBeVisible();
  await page.getByRole('button', { name: 'Settings', exact: true }).click(); await expect(page.getByLabel('Theme', { exact: true })).toBeVisible();
  await page.getByRole('button', { name: 'Preview report' }).click(); await expect(page.getByRole('button', { name: 'Download reviewed report' })).toBeVisible();
  console.log('Native desktop verification passed: real per-core telemetry, process IPC, settings, redacted diagnostics, loopback metrics, disk inventory, tuning discovery, rejected unconfirmed writes, donation toggle, and navigation.');
} finally {
  try {
    await invoke('save_settings', { settings: original });
    expect(await invoke('get_settings')).toEqual(original);
    console.log('Original settings restored and verified.');
  } finally { await browser.close(); }
}
