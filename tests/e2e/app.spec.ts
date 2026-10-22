import { test, expect, type Page } from '@playwright/test';
import AxeBuilder from '@axe-core/playwright';
import { demoSnapshot, demoSpecs } from '../../src/demo';
import { defaultSettings, type DiskInventory, type GpuTuningDevice } from '../../src/types';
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
  await navigate(page, 'Storage'); await page.getByRole('group', { name: 'Storage sections' }).getByRole('button', { name: 'Disk management', exact: true }).click();
  await expect(page.getByText('This preview cannot read or change your disks.', { exact: false })).toBeVisible(); await expect(page.getByRole('button', { name: 'Review change', exact: true })).toHaveCount(0); await expect(page.getByRole('button', { name: 'Apply disk change', exact: true })).toHaveCount(0);
  const product = await (await page.request.get('/product.json')).json();
  await navigate(page, 'Support SysCtrl'); await expect(page.locator('.donation-qr')).toHaveCount(0);
  if (product.donation_qr?.image_path) {
    await page.getByRole('button', { name: 'Show donation QR', exact: true }).click();
    await expect(page.getByRole('img', { name: 'UPI donation QR code' })).toBeVisible(); await expect.poll(() => page.locator('.donation-qr').evaluate((image: HTMLImageElement) => image.naturalWidth)).toBeGreaterThan(0);
    await page.getByRole('button', { name: 'Hide donation QR', exact: true }).click(); await expect(page.locator('.donation-qr')).toHaveCount(0);
  } else { await expect(page.getByText('Donation details are being set up')).toBeVisible(); }
});
test('ordinary browser never presents invented hardware readings', async ({ page }) => {
  await page.goto('/'); await expect(page.getByText('Hardware readings are available in the desktop app.', { exact: false })).toBeVisible(); await expect(page.getByText('NVIDIA GeForce RTX 4070')).toHaveCount(0);
});
for (const theme of ['light', 'dark']) test(`${theme} sections and expanded details have no serious accessibility violations`, async ({ page }) => {
  test.setTimeout(60000); await page.goto('/?demo=1'); await navigate(page, 'Settings'); await page.getByLabel('Theme', { exact: true }).selectOption(theme); await page.getByRole('button', { name: 'Save settings' }).click();
  async function check(name: string) { const result = await new AxeBuilder({ page }).analyze(); expect(result.violations.filter(v => ['serious','critical'].includes(v.impact || '')), `${theme} ${name}`).toEqual([]); }
  for (const name of ['Home', 'Activity', 'Storage', 'Support SysCtrl', 'Settings']) { await navigate(page, name); await check(name); }
  for (const name of ['Apps', 'History', 'Alerts']) { await activity(page, name); await check(name); }
  await navigate(page, 'Home'); await page.getByText('Processor cores', { exact: true }).click(); await page.getByText('About this computer', { exact: true }).click(); await expect(page.getByText('AMD Ryzen 7 7700X')).toBeVisible(); await check('expanded Home');
  await navigate(page, 'Storage'); await page.getByRole('button', { name: 'Preview scan' }).click(); await expect(page.getByText('Scan complete', { exact: true })).toBeVisible(); await check('scan results');
});
test('small viewport has no horizontal page overflow', async ({ page }) => {
  await page.setViewportSize({ width: 680, height: 600 }); await page.goto('/?demo=1');
  for (const name of ['Home', 'Activity', 'Storage', 'Support SysCtrl', 'Settings']) { await navigate(page, name); expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), name).toBeTruthy(); }
  await navigate(page, 'Home'); await page.getByText('Processor cores', { exact: true }).click(); await page.getByText('About this computer', { exact: true }).click(); await expect(page.getByText('AMD Ryzen 7 7700X')).toBeVisible(); expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), 'expanded Home').toBeTruthy();
});

// These cases exercise the UI boundary only. No native command, driver, or disk is accessed.
const MiB = 1024 * 1024;
const inventory: DiskInventory = {
  supported: true, elevated: true, notice: 'UI test fixture; no physical disk is connected.',
  disks: [{ id: 'ui-test-disk', number: 3, name: 'UI test virtual disk', serial: null, partition_style: 'GPT', bus_type: 'File Backed Virtual', size_bytes: 1024 * MiB, largest_free_extent: 423 * MiB, is_boot: false, is_system: false, is_read_only: false, is_offline: false, is_clustered: false, status: 'Online', readonly_reason: null,
    partitions: [{ id: 'ui-test-partition', number: 1, offset_bytes: MiB, size_bytes: 600 * MiB, drive_letter: 'D', label: 'UI test data', filesystem: 'NTFS', free_bytes: 400 * MiB, volume_id: 'ui-test-volume', gpt_type: 'ebd0a0a2-b9e5-4433-87c0-68b6b72699c7', mbr_type: 0, is_boot: false, is_system: false, is_hidden: false, is_read_only: false, is_offline: false, is_active: false, health_status: 'Healthy', encryption_status: 'FullyDecrypted', is_data: true, min_size_bytes: 200 * MiB, max_size_bytes: 1023 * MiB, readonly_reason: null }],
    unallocated_ranges: [{ offset_bytes: 601 * MiB, size_bytes: 422 * MiB }] }],
};
const tuningDevice: GpuTuningDevice = {
  device_id: 'ui-test-gpu', name: 'UI test NVIDIA GPU', power: { current_mw: 100000, default_mw: 100000, min_mw: 50000, max_mw: 150000 },
  graphics_offset: { current_mhz: 0, min_mhz: -200, max_mhz: 200 }, memory_offset: { current_mhz: 0, min_mhz: -500, max_mhz: 500 },
  graphics_clock_mhz: 1500, memory_clock_mhz: 5000, graphics_lock_mhz: [1000, 1500], memory_lock_mhz: [4000, 5000], clock_voltage_write_reason: null, voltage_control: false, fan_control: false, voltage: null, graphics_target: null, unavailable_reasons: ['Voltage control is unavailable.'],
};
interface NativeUiMock {
  calls: { name: string; args: Record<string, unknown> }[];
  holdDisk: boolean; holdTuning: boolean; diskError: string | null; tuningError: string | null;
  finishDisk?: () => void; finishTuning?: () => void;
  finishResize?: () => void;
}
type MockWindow = Window & typeof globalThis & { __SYSCTRL_UI_TEST__: NativeUiMock };

async function mockNative(page: Page, options: { recoveryVm?: boolean; preparationFailure?: boolean; scheduleFailure?: boolean; holdDisk?: boolean; holdTuning?: boolean; amd?: boolean; holdResize?: boolean; blockedExpansion?: boolean; routeFixture?: boolean; diskWarnings?: string[]; administrator?: boolean; hardwareUnvalidated?: boolean; cpuUnavailable?: boolean; cpuReadbackMismatch?: boolean; savedCpu?: boolean; staleBatch?: boolean } = {}) {
  await page.addInitScript(({ inventory, tuningDevice, snapshot, specs, settings, options }) => {
    const state: NativeUiMock = { calls: [], holdDisk: !!options.holdDisk, holdTuning: !!options.holdTuning, diskError: null, tuningError: null };
    const target = window as MockWindow & { isTauri: boolean; __TAURI_INTERNALS__: unknown; __TAURI_EVENT_PLUGIN_INTERNALS__: unknown };
    target.isTauri = true; target.__SYSCTRL_UI_TEST__ = state;
    let nextCallback = 1; let nextPlan = 40;
    const callbacks = new Map<number, (event: unknown) => void>(); const timers = new Map<number, ReturnType<typeof setInterval>>();
    const clone = <T,>(value: T): T => structuredClone(value);
    let lastBatch: any = null;
    let recoveryJob: any = { state: 'unavailable', can_schedule: false, blockers: [], job_id: null, operation_index: 0, operation_count: 0, writes_started: false, results: [], error: null, reviewed_plan: null };
    if (options.recoveryVm) {
      const storage = clone(inventory.disks[0]); storage.id = 'vm-storage'; storage.number = 4; storage.size_bytes = 8 * 1024 ** 3;
      storage.partitions = [{ ...clone(storage.partitions[0]), id: 'vm-storage-partition', size_bytes: 7 * 1024 ** 3, free_bytes: 6 * 1024 ** 3, encryption_status: 'unencrypted', drive_letter: 'S' }];
      inventory.disks.push(storage);
    }
    if (options.routeFixture) {
      const first = inventory.disks[0].partitions[0]; first.size_bytes = 500 * 1048576;
      inventory.disks[0].partitions.push({ ...clone(first), id: 'ui-test-recovery', number: 2, offset_bytes: 501 * 1048576, size_bytes: 100 * 1048576, drive_letter: null, label: 'Recovery', is_data: false, is_hidden: true, readonly_reason: 'Recovery partition', min_size_bytes: null, max_size_bytes: null });
    }
    const tuning = { platform: 'windows', available: true, message: 'UI test fixture; no graphics driver is connected.', driver_version: 'UI test', devices: [tuningDevice] };
    tuning.devices[0].clock_voltage_write_reason = options.hardwareUnvalidated ? 'Clock and voltage writes are unavailable: dedicated physical hardware validation is missing.' : null;
    const cpuOriginal = { cpu_id: 'UI-test-CPU', scheme_id: '381b4222-f694-41f0-9685-ff5bb260df2e', groups: [{ setting_id: '75b0ae3f-bce0-45a7-8c89-c9611c25e100', ac_mhz: 0, dc_mhz: 1800 }] };
    const cpu = { platform: 'windows', cpu_name: 'UI test CPU', vendor: 'UI test', policy: options.cpuUnavailable ? null : clone(cpuOriginal), frequency_cap: { available: !options.cpuUnavailable, reason: options.cpuUnavailable ? 'SysCtrl has no CPU frequency-cap backend for this platform.' : null, evidence: 'UI test fixture; no real power policy is connected.' }, overclocking: { available: false, reason: 'SysCtrl has no supported vendor integration for this control.', evidence: 'No licensed CPU SDK.' }, undervolting: { available: false, reason: 'SysCtrl has no supported vendor integration for this control.', evidence: 'No licensed CPU SDK.' }, can_restore: !!options.savedCpu, restore_reason: 'No original CPU policy is saved.', physical_validation: 'not_tested' };
    if(options.amd) Object.assign(tuning.devices[0], {device_id:'AMD-504349',name:'UI test AMD GPU',power:null,graphics_offset:null,memory_offset:null,graphics_lock_mhz:[],memory_lock_mhz:[],voltage_control:true,voltage:{current:1000,min:800,max:1200,step:10},graphics_target:{current:2000,min:1000,max:2500,step:1}});
    const currentSnapshot = () => ({ ...clone(snapshot), timestamp_ms: Date.now(), demo: false });
    target.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener: (_event: string, id: number) => { clearInterval(timers.get(id)); timers.delete(id); callbacks.delete(id); } };
    target.__TAURI_INTERNALS__ = {
      transformCallback: (callback: (event: unknown) => void) => { const id = nextCallback++; callbacks.set(id, callback); return id; },
      invoke: async (name: string, args: Record<string, any> = {}) => {
        state.calls.push({ name, args: clone(args) });
        switch (name) {
          case 'plugin:event|listen': {
            const id = args.handler as number;
            if (args.event === 'sysctrl://snapshot') timers.set(id, setInterval(() => callbacks.get(id)?.({ event: args.event, id, payload: currentSnapshot() }), 1000));
            return id;
          }
          case 'plugin:event|unlisten': return null;
          case 'get_snapshot': return currentSnapshot();
          case 'get_settings': return clone(settings);
          case 'get_system_specs': return clone(specs);
          case 'get_capabilities': return { platform: 'windows', experimental: false, administrator: options.administrator ?? true, administrator_required: true, fan_control: false, gpu_sensors: true, updates_configured: false, metrics_status: 'disabled', settings_warning: null, tray_available: false, storage_analyzer: true, overclocking: true, undervolting: false, partition_writes: true };
          case 'get_storage_scan': return null;
          case 'get_disk_inventory': return clone(inventory);
          case 'get_disk_recovery_status': return clone(recoveryJob);
          case 'prepare_disk_recovery': {
            if (!args.acknowledgeBackupWarning || args.planId !== 'ui-review') throw new Error('Invalid review approval');
            if (options.preparationFailure) {
              recoveryJob = { ...recoveryJob, state: 'preparing', can_schedule: false, job_id: 'ui-job', operation_count: 1, error: 'Scratch reservation failed; cancel this prepared job.' };
              throw new Error(recoveryJob.error);
            }
            const reviewed = { ...clone(lastBatch), plan_id: 'ui-reviewed-ready', can_schedule: true, confirmation_text: 'APPLY VMREVIEW', blockers: [], recovery_readiness: { execution_scope: 'qemu_validation', recovery_image_prepared: true, safe_storage_verified: true, blockers: [] } };
            recoveryJob = { ...recoveryJob, state: 'prepared', can_schedule: true, job_id: 'ui-job', operation_count: 1, reviewed_plan: reviewed }; return clone(recoveryJob);
          }
          case 'schedule_disk_batch': {
            if (args.planId !== 'ui-reviewed-ready' || args.confirmation !== 'APPLY VMREVIEW' || !args.acknowledgeBackupWarning || 'draft' in args) throw new Error('Exact immutable review required');
            if (options.scheduleFailure) {
              recoveryJob = { ...recoveryJob, state: 'failed', can_schedule: false, reviewed_plan: null, error: 'Persistent recovery boot scheduling failed. Cancel this job before making other disk changes.' };
              throw new Error(recoveryJob.error);
            }
            recoveryJob = { ...recoveryJob, state: 'scheduled', can_schedule: false, reviewed_plan: null }; return clone(recoveryJob);
          }
          case 'cancel_disk_recovery': recoveryJob = { ...recoveryJob, state: 'cancelled', can_schedule: false, reviewed_plan: null }; return clone(recoveryJob);
          case 'inspect_disk_resize': return new Promise(resolve => {
            state.finishResize = () => resolve({ disk_id: 'ui-test-disk', partition_id: 'ui-test-partition', current_size_bytes: 600 * 1048576,
              min_size_bytes: 200 * 1048576, max_size_bytes: (options.blockedExpansion ? 600 : 1022) * 1048576,
              expandable_bytes: options.blockedExpansion ? 0 : 422 * 1048576, non_adjacent_free_bytes: options.blockedExpansion ? 100 * 1048576 : 0,
              blocked_reason: null, explanation: options.blockedExpansion ? 'Partition 2 blocks expansion. Moving partitions requires a separate offline engine, which is not available yet.' : 'Windows reports room to expand into adjacent space on the right.' });
            if (!options.holdResize) state.finishResize();
          });
          case 'preview_disk_operation': return { plan_id: ++nextPlan, expires_at_ms: Date.now() + 120000, request: clone(args.request), summary: `UI test review: ${args.request.operation} UI test data on Disk 3.`, warnings: ['Keep a verified backup. This test does not touch a disk.'], confirmation_text: 'CONFIRM DISK 3' };
          case 'apply_disk_operation': return new Promise((resolve, reject) => {
            state.finishDisk = () => state.diskError ? reject({ code: 'disk_changed', message: state.diskError }) : resolve({ message: 'UI test disk change completed.', warnings: options.diskWarnings ?? [], inventory: clone(inventory) });
            if (!state.holdDisk) state.finishDisk();
          });
          case 'get_cpu_tuning_status': return clone(cpu);
          case 'restore_cpu_policy': return new Promise((resolve, reject) => {
            state.finishTuning = () => {
              if (state.tuningError) { reject({ code: 'power_policy_error', message: state.tuningError }); return; }
              const action = { kind: 'restore', ac_mhz: 0, dc_mhz: 1800 };
              const requested = action.kind === 'restore' ? clone(cpuOriginal) : { ...clone(cpuOriginal), groups: [{ ...cpuOriginal.groups[0], ac_mhz: action.ac_mhz, dc_mhz: action.dc_mhz }] };
              if (!options.cpuReadbackMismatch) cpu.policy = clone(requested);
              cpu.can_restore = action.kind !== 'restore'; cpu.restore_reason = cpu.can_restore ? '' : 'No original CPU policy is saved.';
              resolve({ requested, readback: clone(cpu.policy), accepted: true, verified: !options.cpuReadbackMismatch, restored_after_failure: false, message: options.cpuReadbackMismatch ? 'Policy readback differs; measured clocks remain unverified.' : 'UI test power policy readback matched. This is not physical validation.' });
            };
            if (!state.holdTuning) state.finishTuning();
          });
          case 'get_tuning_status': return clone(tuning);
          case 'restore_gpu_defaults': return { requested: { kind: 'reset_all' }, verified: false, device: clone(tuning.devices[0]), changed: true, steps: [{ action: 'reset_all', success: false, message: 'UI test: clock reset rejected.' }], message: 'Only some GPU defaults were restored.' };
          case 'plugin:autostart|is_enabled': return false;
          case 'preview_disk_batch': {
            if (options.staleBatch) throw new Error('The actual disk changed. Discard this draft.');
            const projected = clone(inventory.disks[0]);
            for (const edit of args.draft.edits) {
              if (edit.kind === 'resize') { const p = projected.partitions.find(p => p.id === edit.partition_id)!; p.size_bytes = edit.size_bytes; p.offset_bytes = edit.offset_bytes; }
              if (edit.kind === 'create') projected.partitions.push({ ...clone(projected.partitions[0]), id: edit.draft_id, offset_bytes: edit.offset_bytes, size_bytes: edit.size_bytes, label: edit.label, drive_letter: edit.drive_letter });
            }
            const end = Math.max(...projected.partitions.map(p => p.offset_bytes + p.size_bytes));
            projected.unallocated_ranges = [{ offset_bytes: end, size_bytes: projected.size_bytes - 1048576 - end }];
            lastBatch = { plan_id: 'ui-review', geometry_digest: 'ui-geometry', expires_at_ms: Date.now() + 600000, filesystem_limits: [], recovery_readiness: { execution_scope: options.recoveryVm ? 'qemu_validation' : 'unavailable', recovery_image_prepared: false, safe_storage_verified: false, blockers: ['Physical recovery execution is unfinished.'] }, projected, steps: args.draft.edits.map((edit: any) => ({ description: `Pending ${edit.kind}` })), requires_recovery: true, can_schedule: false, blockers: ['Physical recovery execution is unfinished.'], confirmation_text: 'APPLY DISK 3' };
            return clone(lastBatch);
          }
          default: throw new Error(`Unexpected UI test command: ${name}`);
        }
      },
    };
  }, { inventory, tuningDevice, snapshot: demoSnapshot(), specs: demoSpecs, settings: defaultSettings, options });
  await page.goto('/'); await expect(page.getByText('Live readings', { exact: true })).toBeVisible();
}
async function diskTools(page: Page) {
  await navigate(page, 'Storage'); await page.getByRole('group', { name: 'Storage sections' }).getByRole('button', { name: 'Disk management', exact: true }).click();
  await expect(page.getByLabel('Disk operation', { exact: true })).toBeEnabled();
}
async function writeCalls(page: Page, name: string) {
  return page.evaluate(name => (window as MockWindow).__SYSCTRL_UI_TEST__.calls.filter(call => call.name === name), name);
}

test('tuning is removed and legacy restoration needs confirmation with honest readback', async ({ page }) => {
  await mockNative(page, { savedCpu: true, cpuReadbackMismatch: true });
  await expect(page.getByRole('button', { name: 'Tuning Pro', exact: true })).toHaveCount(0);
  const nav = page.getByRole('navigation', { name: 'Main navigation' });
  await expect(nav.getByRole('button').last()).toHaveAttribute('aria-label', 'Support SysCtrl');
  await navigate(page, 'Settings'); await page.getByText('Restore settings from earlier versions', { exact: true }).click();
  await page.getByRole('button', { name: 'Check restoration options' }).click();
  await page.getByRole('button', { name: 'Review CPU restoration' }).click();
  await expect(page.getByRole('button', { name: 'Confirm restoration' })).toBeDisabled();
  await page.getByLabel('I understand and want to restore these settings').check();
  await page.getByRole('button', { name: 'Confirm restoration' }).click();
  await expect(page.getByText('Restoration is not fully verified', { exact: true })).toBeVisible();
  expect((await writeCalls(page, 'restore_cpu_policy'))[0].args.request).not.toHaveProperty('action');
  expect(await writeCalls(page, 'apply_cpu_tuning')).toHaveLength(0);
  await page.getByRole('button', { name: 'Check restoration options' }).click();
  await page.getByRole('button', { name: 'Review GPU defaults' }).click();
  await page.getByLabel('I understand and want to restore these settings').check();
  await page.getByRole('button', { name: 'Confirm restoration' }).click();
  await expect(page.getByText('Only some GPU defaults were restored.')).toBeVisible();
  expect(await writeCalls(page, 'apply_gpu_tuning')).toHaveLength(0);
});

test('restoration locks navigation until a failed request finishes', async ({ page }) => {
  await mockNative(page, { savedCpu: true, holdTuning: true }); await navigate(page, 'Settings');
  await page.getByText('Restore settings from earlier versions', { exact: true }).click();
  await page.getByRole('button', { name: 'Check restoration options' }).click();
  await page.getByRole('button', { name: 'Review CPU restoration' }).click();
  await page.getByLabel('I understand and want to restore these settings').check(); await page.getByRole('button', { name: 'Confirm restoration' }).click();
  await expect(page.getByRole('button', { name: 'Home', exact: true })).toBeDisabled();
  await expect(page.getByRole('button', { name: 'Cancel restoration' })).toBeDisabled();
  await page.evaluate(() => { const s = (window as MockWindow).__SYSCTRL_UI_TEST__; s.tuningError = 'Restore refused because the policy changed.'; s.finishTuning!(); });
  await expect(page.getByRole('alert')).toContainText('policy changed');
  await expect(page.getByRole('button', { name: 'Home', exact: true })).toBeEnabled();
});

test('partition draft queues shrink then create, survives reload and never schedules writes', async ({ page }) => {
  await mockNative(page); await diskTools(page);
  const panel = page.getByRole('region', { name: 'Pending partition changes' });
  await panel.getByRole('group', { name: 'Proposed disk layout' }).getByRole('button').first().click();
  await page.getByLabel('Popup partition size (MiB)', { exact: true }).fill('400');
  await page.getByRole('button', { name: 'Add pending change' }).click();
  await expect(panel.getByText('1 pending', { exact: true })).toBeVisible();
  await panel.getByRole('group', { name: 'Proposed disk layout' }).getByRole('button', { name: /Unallocated/ }).click();
  await page.getByLabel('New drive name', { exact: true }).fill('Archive'); await page.getByLabel('New drive size (MiB)', { exact: true }).fill('100');
  await page.getByRole('button', { name: 'Add pending drive' }).click();
  await expect(panel.getByText('2 pending', { exact: true })).toBeVisible();
  await page.reload(); await diskTools(page); await expect(panel.getByText('2 pending', { exact: true })).toBeVisible();
  await panel.getByRole('button', { name: 'Review pending changes' }).click();
  await expect(panel.getByRole('button', { name: 'Apply and restart' })).toBeDisabled();
  await panel.getByRole('button', { name: 'Undo last change' }).click(); await expect(panel.getByText('1 pending', { exact: true })).toBeVisible();
  await panel.getByRole('button', { name: 'Discard all' }).click(); await expect(panel.getByText('0 pending', { exact: true })).toBeVisible();
  expect(await writeCalls(page, 'schedule_disk_batch')).toHaveLength(0); expect(await writeCalls(page, 'apply_disk_operation')).toHaveLength(0);
});

test('changed disk invalidates a saved draft and review stays unavailable', async ({ page }) => {
  await mockNative(page, { staleBatch: true }); await diskTools(page);
  const panel = page.getByRole('region', { name: 'Pending partition changes' });
  await panel.getByRole('group', { name: 'Proposed disk layout' }).getByRole('button').first().click();
  await page.getByLabel('Popup partition size (MiB)', { exact: true }).fill('400'); await page.getByRole('button', { name: 'Add pending change' }).click();
  await expect(panel.getByRole('alert')).toContainText('actual disk changed');
  await expect(panel.getByRole('button', { name: 'Review pending changes' })).toBeDisabled();
  await panel.getByRole('button', { name: 'Discard all' }).click(); await expect(panel.getByRole('alert')).toHaveCount(0);
});

test('disk review needs exact typed confirmation and changing a size invalidates it', async ({ page }) => {
  await mockNative(page); await diskTools(page);
  await page.getByLabel('New partition size (MiB)', { exact: false }).fill('450'); await page.getByRole('button', { name: 'Review change', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'Review your change' })).toBeVisible(); const apply = page.getByRole('button', { name: 'Apply disk change', exact: true });
  await expect(apply).toBeDisabled(); await page.getByLabel('Disk change confirmation').fill('CONFIRM DISK 3 '); await expect(apply).toBeDisabled();
  await page.getByLabel('Disk change confirmation').fill('CONFIRM DISK 3'); await expect(apply).toBeEnabled();
  await page.getByLabel('New partition size (MiB)', { exact: false }).fill('449'); await expect(page.getByRole('heading', { name: 'Review your change' })).toHaveCount(0);
  expect(await writeCalls(page, 'apply_disk_operation')).toHaveLength(0);
  await page.getByRole('button', { name: 'Review change', exact: true }).click(); await expect(page.getByLabel('Disk change confirmation')).toHaveValue(''); await expect(apply).toBeDisabled();
  const reviews = await writeCalls(page, 'preview_disk_operation'); expect(reviews).toHaveLength(2); expect(reviews[1].args.request).toMatchObject({ operation: 'resize', size_bytes: 449 * MiB });
  await page.getByRole('button', { name: 'Cancel review', exact: true }).click(); await expect(apply).toHaveCount(0);
});

test('expired disk reviews cannot be applied even with the correct confirmation', async ({ page }) => {
  await page.clock.install(); await mockNative(page); await diskTools(page);
  await page.getByLabel('New partition size (MiB)', { exact: false }).fill('450'); await page.getByRole('button', { name: 'Review change', exact: true }).click();
  await page.getByLabel('Disk change confirmation').fill('CONFIRM DISK 3'); await expect(page.getByRole('button', { name: 'Apply disk change', exact: true })).toBeEnabled();
  await page.clock.fastForward(121000); await expect(page.getByText('This review expired. Refresh the disk map and review again.', { exact: true })).toBeVisible(); await expect(page.getByRole('button', { name: 'Apply disk change', exact: true })).toBeDisabled();
  expect(await writeCalls(page, 'apply_disk_operation')).toHaveLength(0);
  await page.getByRole('button', { name: 'Refresh disks', exact: true }).click(); await expect(page.getByRole('heading', { name: 'Review your change' })).toHaveCount(0);
});

test('disk writes lock navigation and native failure requires a fresh review without success', async ({ page }) => {
  await mockNative(page, { holdDisk: true }); await diskTools(page);
  await page.getByLabel('Disk operation', { exact: true }).selectOption('delete'); await expect(page.getByText('Deleting removes the selected partition and its files.', { exact: false })).toBeVisible();
  await page.getByRole('button', { name: 'Review change', exact: true }).click(); await page.getByLabel('Disk change confirmation').fill('CONFIRM DISK 3'); await page.getByRole('button', { name: 'Apply disk change', exact: true }).click();
  await expect(page.getByText('Windows is applying your change.', { exact: false })).toBeVisible();
  const nav = page.getByRole('navigation', { name: 'Main navigation' });
  for (const name of ['Home', 'Activity', 'Support SysCtrl', 'Settings']) await expect(nav.getByRole('button', { name, exact: true })).toBeDisabled();
  await expect(page.getByRole('link', { name: 'SysCtrl home', exact: true })).toHaveAttribute('aria-disabled', 'true');
  for (const name of ['Space & files', 'Disk management']) await expect(page.getByRole('group', { name: 'Storage sections' }).getByRole('button', { name, exact: true })).toBeDisabled();
  await expect(page.getByRole('button', { name: 'Refresh disks', exact: true })).toBeDisabled(); await expect(page.getByRole('button', { name: 'Cancel review', exact: true })).toBeDisabled(); await expect(page.getByLabel('Disk operation')).toBeDisabled();
  await page.evaluate(() => { const state = (window as MockWindow).__SYSCTRL_UI_TEST__; state.diskError = 'The disk changed before applying.'; state.finishDisk!(); });
  await expect(page.getByRole('alert')).toContainText('The disk changed before applying.'); await expect(page.getByRole('alert')).toContainText('A Windows operation may have already changed the disk.');
  await expect(page.getByText('UI test disk change completed.', { exact: true })).toHaveCount(0); await expect(page.getByRole('heading', { name: 'Review your change' })).toHaveCount(0); await expect(nav.getByRole('button', { name: 'Home', exact: true })).toBeEnabled();
  expect(await writeCalls(page, 'apply_disk_operation')).toEqual([{ name: 'apply_disk_operation', args: { planId: 41, confirmation: 'CONFIRM DISK 3' } }]); expect((await writeCalls(page, 'get_disk_inventory')).length).toBeGreaterThanOrEqual(2);
});

test('creating a partition reviews the chosen free space and filesystem before applying', async ({ page }) => {
  await mockNative(page); await diskTools(page); await page.getByLabel('Disk operation', { exact: true }).selectOption('create');
  await expect(page.getByLabel('Unallocated space', { exact: true })).toBeVisible(); await page.getByLabel('New partition size (MiB)', { exact: false }).fill('384'); await page.getByLabel('Filesystem', { exact: true }).selectOption('exFAT'); await page.getByLabel('Volume label', { exact: true }).fill('Archive');
  await page.getByRole('button', { name: 'Review change', exact: true }).click();
  expect((await writeCalls(page, 'preview_disk_operation'))[0].args.request).toEqual({ disk_id: 'ui-test-disk', partition_id: null, operation: 'create', size_bytes: 384 * MiB, offset_bytes: 601 * MiB, drive_letter: null, filesystem: 'exFAT', label: 'Archive' });
  expect(await writeCalls(page, 'apply_disk_operation')).toHaveLength(0);
  await page.getByLabel('Disk change confirmation').fill('CONFIRM DISK 3'); await page.getByRole('button', { name: 'Apply disk change', exact: true }).click();
  await expect(page.getByText('UI test disk change completed.', { exact: true })).toBeVisible(); await expect(page.getByRole('heading', { name: 'Review your change' })).toHaveCount(0);
});

test('guided expansion checks real limits and fills the form without applying', async ({ page }) => {
  await mockNative(page); await diskTools(page);
  await page.getByRole('button', { name: 'Check resize limits', exact: true }).click();
  await expect(page.getByText('Windows reports room to expand into adjacent space on the right.', { exact: true })).toBeVisible();
  await page.getByRole('button', { name: 'Use maximum size', exact: true }).click();
  await expect(page.getByLabel('New partition size (MiB)', { exact: false })).toHaveValue('1022');
  expect(await writeCalls(page, 'apply_disk_operation')).toHaveLength(0);
  expect(await writeCalls(page, 'preview_disk_operation')).toHaveLength(0);
  await page.getByRole('button', { name: 'Review change', exact: true }).click();
  expect((await writeCalls(page, 'preview_disk_operation'))[0].args.request).toMatchObject({ operation: 'resize', size_bytes: 1022 * MiB });
  await page.getByRole('button', { name: 'Refresh disks', exact: true }).click();
  await expect(page.getByRole('button', { name: 'Use maximum size', exact: true })).toHaveCount(0);
  await expect(page.getByRole('heading', { name: 'Review your change' })).toHaveCount(0);
  const result = await new AxeBuilder({ page }).analyze();
  expect(result.violations.filter(v => ['serious','critical'].includes(v.impact || ''))).toEqual([]);
});

test('blocked expansion explains relocation and stale checks cannot refill a refreshed form', async ({ page }) => {
  await mockNative(page, { blockedExpansion: true }); await diskTools(page);
  await page.getByRole('button', { name: 'Check resize limits', exact: true }).click();
  await expect(page.getByText('Partition 2 blocks expansion.', { exact: false })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Use maximum size', exact: true })).toHaveCount(0);
  expect(await writeCalls(page, 'apply_disk_operation')).toHaveLength(0);
});

test('an inspection completed after refreshing is discarded', async ({ page }) => {
  await mockNative(page, { holdResize: true }); await diskTools(page);
  await page.getByRole('button', { name: 'Check resize limits', exact: true }).click();
  await expect(page.getByRole('button', { name: 'Checking sizes...', exact: true })).toBeDisabled();
  await page.getByRole('button', { name: 'Refresh disks', exact: true }).click();
  await expect(page.getByRole('button', { name: 'Check resize limits', exact: true })).toBeEnabled();
  await page.evaluate(() => (window as MockWindow).__SYSCTRL_UI_TEST__.finishResize!());
  await expect(page.getByRole('button', { name: 'Use maximum size', exact: true })).toHaveCount(0);
  expect(await writeCalls(page, 'apply_disk_operation')).toHaveLength(0);
});

for (const operation of ['optimize', 'check_filesystem']) test(`${operation} reviews only the volume and still requires exact confirmation`, async ({ page }) => {
  await mockNative(page); await diskTools(page);
  await page.getByLabel('Disk operation', { exact: true }).selectOption(operation);
  await expect(page.getByLabel('New partition size (MiB)', { exact: false })).toHaveCount(0);
  await page.getByRole('button', { name: 'Review change', exact: true }).click();
  expect((await writeCalls(page, 'preview_disk_operation'))[0].args.request).toEqual({ disk_id: 'ui-test-disk', partition_id: 'ui-test-partition', operation, size_bytes: null, offset_bytes: null, drive_letter: null, filesystem: null, label: null });
  await expect(page.getByRole('button', { name: 'Apply disk change', exact: true })).toBeDisabled();
  expect(await writeCalls(page, 'apply_disk_operation')).toHaveLength(0);
  await page.getByLabel('Disk change confirmation').fill('CONFIRM DISK 3');
  await page.getByRole('button', { name: 'Apply disk change', exact: true }).click();
  await expect(page.getByText('UI test disk change completed.', { exact: true })).toBeVisible();
  expect(await writeCalls(page, 'apply_disk_operation')).toHaveLength(1);
});


test('volume rename does not request formatting and map segments select their targets', async ({ page }) => {
  await mockNative(page); await diskTools(page);
  await page.getByRole('group', { name: 'Disk 3 partition map', exact: true }).getByRole('button', { name: /Unallocated/ }).click();
  await expect(page.getByLabel('Disk operation', { exact: true })).toHaveValue('create');
  await page.getByRole('button', { name: 'Close partition editor', exact: true }).click();
  await page.getByRole('group', { name: 'Disk 3 partition map', exact: true }).getByRole('button', { name: /UI test data/ }).click();
  await expect(page.getByLabel('Disk operation', { exact: true })).toHaveValue('resize');
  await page.getByRole('button', { name: 'Close partition editor', exact: true }).click();
  await page.getByLabel('Disk operation', { exact: true }).selectOption('rename');
  await page.getByLabel('New volume label', { exact: true }).fill('My files');
  await expect(page.getByLabel('Filesystem', { exact: true })).toHaveCount(0);
  await page.getByRole('button', { name: 'Review change', exact: true }).click();
  expect((await writeCalls(page, 'preview_disk_operation'))[0].args.request).toEqual({ disk_id: 'ui-test-disk', partition_id: 'ui-test-partition', operation: 'rename', size_bytes: null, offset_bytes: null, drive_letter: null, filesystem: null, label: 'My files' });
  expect(await writeCalls(page, 'apply_disk_operation')).toHaveLength(0);
  const result = await new AxeBuilder({ page }).analyze();
  expect(result.violations.filter(v => ['serious','critical'].includes(v.impact || ''))).toEqual([]);
});


test('Windows maintenance warnings are visible and do not trigger an automatic retry', async ({ page }) => {
  await mockNative(page, { diskWarnings: ['This media does not support the requested maintenance.'] }); await diskTools(page);
  await page.getByLabel('Disk operation', { exact: true }).selectOption('optimize');
  await page.getByRole('button', { name: 'Review change', exact: true }).click();
  await page.getByLabel('Disk change confirmation').fill('CONFIRM DISK 3');
  await page.getByRole('button', { name: 'Apply disk change', exact: true }).click();
  await expect(page.getByRole('alert')).toContainText('Windows reported warnings');
  await expect(page.getByRole('alert')).toContainText('This media does not support the requested maintenance.');
  expect(await writeCalls(page, 'apply_disk_operation')).toHaveLength(1);
});


test('partition popup resizes with keyboard edges and reviews without writing', async ({ page }) => {
  await mockNative(page); await diskTools(page);
  const segment = page.getByRole('group', { name: 'Disk 3 partition map', exact: true }).getByRole('button', { name: /UI test data/ });
  await segment.click();
  const dialog = page.getByRole('dialog'); await expect(dialog).toBeVisible();
  await expect(page.getByRole('button', { name: 'Close partition editor' })).toBeFocused();
  const right = dialog.getByRole('slider', { name: 'Right partition edge', exact: true });
  await expect(right).toBeEnabled(); await right.focus(); await right.press('ArrowLeft');
  await expect(dialog.getByLabel('Popup partition size (MiB)', { exact: true })).toHaveValue('599');
  await expect(dialog.getByText('After applying, the freed space appears to the right.', { exact: false })).toBeVisible();
  expect(await writeCalls(page, 'preview_disk_operation')).toHaveLength(0); expect(await writeCalls(page, 'apply_disk_operation')).toHaveLength(0);
  await dialog.getByRole('button', { name: 'Review resize', exact: true }).click();
  await expect(dialog).toHaveCount(0); await expect(page.getByRole('heading', { name: 'Review your change' })).toBeFocused();
  expect((await writeCalls(page, 'preview_disk_operation'))[0].args.request).toEqual({ disk_id: 'ui-test-disk', partition_id: 'ui-test-partition', operation: 'resize', size_bytes: 599 * MiB, offset_bytes: null, drive_letter: null, filesystem: null, label: null });
  await expect(page.getByRole('button', { name: 'Apply disk change', exact: true })).toBeDisabled();
});

test('left edge and whole-partition moves remain explicit non-writing recovery previews', async ({ page }) => {
  await mockNative(page); await diskTools(page);
  const segment = page.getByRole('group', { name: 'Disk 3 partition map', exact: true }).getByRole('button', { name: /UI test data/ });
  await segment.click(); const dialog = page.getByRole('dialog');
  const left = dialog.getByRole('slider', { name: 'Left partition edge', exact: true }); await expect(left).toBeEnabled(); await left.focus(); await left.press('ArrowRight');
  await expect(dialog.getByText('Recovery preview only', { exact: true })).toBeVisible();
  await expect(dialog.getByRole('button', { name: 'Review resize' })).toBeDisabled();
  await dialog.getByRole('button', { name: 'Reset proposal' }).click();
  await dialog.getByRole('button', { name: 'Preview moving partition' }).focus(); await dialog.getByRole('button', { name: 'Preview moving partition' }).press('ArrowRight');
  await expect(dialog.getByRole('button', { name: 'Review resize' })).toBeDisabled();
  await expect(dialog.getByText('Recovery preview only', { exact: true })).toBeVisible();
  await page.keyboard.press('Escape'); await expect(dialog).toHaveCount(0); await expect(segment).toBeFocused();
  expect(await writeCalls(page, 'preview_disk_operation')).toHaveLength(0); expect(await writeCalls(page, 'apply_disk_operation')).toHaveLength(0);
});

test('unallocated popup creates a named drive with an explicit confirmed review', async ({ page }) => {
  await mockNative(page); await diskTools(page);
  await page.getByRole('group', { name: 'Disk 3 partition map', exact: true }).getByRole('button', { name: /Unallocated/ }).click();
  const dialog = page.getByRole('dialog'); await dialog.getByLabel('New drive name').fill('Documents');
  await dialog.getByLabel('New drive size (MiB)', { exact: true }).fill('256');
  await dialog.getByLabel('Popup drive letter').selectOption('E'); await dialog.getByLabel('Popup filesystem').selectOption('exFAT');
  await dialog.getByLabel('New drive name').fill('Documents');
  await dialog.getByRole('button', { name: 'Review new drive', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'Review your change' })).toBeVisible();
  expect((await writeCalls(page, 'preview_disk_operation'))[0].args.request).toEqual({ disk_id: 'ui-test-disk', partition_id: null, operation: 'create', size_bytes: 256 * MiB, offset_bytes: 601 * MiB, drive_letter: 'E', filesystem: 'exFAT', label: 'Documents' });
  expect(await writeCalls(page, 'apply_disk_operation')).toHaveLength(0);
});

test('unallocated extension queries native bounds before reviewing', async ({ page }) => {
  await mockNative(page); await diskTools(page);
  await page.getByRole('group', { name: 'Disk 3 partition map', exact: true }).getByRole('button', { name: /Unallocated/ }).click();
  const dialog = page.getByRole('dialog'); await dialog.getByRole('button', { name: 'Extend another drive' }).click();
  await expect(dialog.getByRole('heading', { name: 'Space is already adjacent on the right' })).toBeVisible();
  await dialog.getByRole('button', { name: 'Review extension', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'Review your change' })).toBeVisible();
  expect(await writeCalls(page, 'inspect_disk_resize')).toHaveLength(1);
  expect((await writeCalls(page, 'preview_disk_operation'))[0].args.request).toMatchObject({ operation: 'resize', size_bytes: 1022 * MiB });
  expect(await writeCalls(page, 'apply_disk_operation')).toHaveLength(0);
});

test('partition popup stays accessible and contains focus at narrow widths', async ({ page }) => {
  await page.setViewportSize({ width: 800, height: 900 }); await mockNative(page); await diskTools(page);
  await page.getByRole('group', { name: 'Disk 3 partition map', exact: true }).getByRole('button', { name: /UI test data/ }).click();
  const dialog = page.getByRole('dialog'); await expect(dialog.getByRole('slider', { name: 'Right partition edge', exact: true })).toBeEnabled();
  await page.getByRole('button', { name: 'Close partition editor' }).press('Shift+Tab');
  expect(await page.evaluate(() => document.querySelector('dialog')?.contains(document.activeElement))).toBe(true);
  const result = await new AxeBuilder({ page }).analyze(); expect(result.violations.filter(v => ['serious','critical'].includes(v.impact || ''))).toEqual([]);
  await page.setViewportSize({ width: 375, height: 740 });
  expect(await dialog.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
  await page.screenshot({ path: '.tools/partition-popup-mobile.png' });
});


test('nonadjacent space explains protected partition moves without offering a write', async ({ page }) => {
  await mockNative(page, { routeFixture: true }); await diskTools(page);
  await page.getByRole('group', { name: 'Disk 3 partition map', exact: true }).getByRole('button', { name: /Unallocated/ }).click();
  const dialog = page.getByRole('dialog'); await dialog.getByRole('button', { name: 'Extend another drive' }).click();
  await expect(dialog.getByRole('heading', { name: 'How this space would reach the drive' })).toBeVisible();
  await expect(dialog.getByRole('listitem')).toContainText('Move Recovery right by 422.0 MiB.');
  await expect(dialog.getByText('Recovery partition; requires separate recovery support.', { exact: false })).toBeVisible();
  await expect(dialog.getByRole('button', { name: 'Review extension' })).toHaveCount(0);
  expect(await writeCalls(page, 'preview_disk_operation')).toHaveLength(0); expect(await writeCalls(page, 'apply_disk_operation')).toHaveLength(0);
});

test('pointer edge dragging changes the proposal and cancelling discards it', async ({ page }) => {
  await mockNative(page); await diskTools(page);
  const segment = page.getByRole('group', { name: 'Disk 3 partition map', exact: true }).getByRole('button', { name: /UI test data/ }); await segment.click();
  const dialog = page.getByRole('dialog'); const handle = dialog.getByRole('slider', { name: 'Right partition edge', exact: true }); await expect(handle).toBeEnabled();
  const box = (await handle.boundingBox())!; await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2); await page.mouse.down(); await page.mouse.move(box.x - 70, box.y + box.height / 2, { steps: 8 }); await page.mouse.up();
  const size = Number(await dialog.getByLabel('Popup partition size (MiB)', { exact: true }).inputValue()); expect(size).toBeLessThan(600); expect(size).toBeGreaterThanOrEqual(200);
  await page.screenshot({ path: '.tools/partition-popup-desktop.png' });
  await dialog.getByRole('button', { name: 'Close partition editor' }).click(); await segment.click();
  await expect(page.getByRole('dialog').getByLabel('Popup partition size (MiB)', { exact: true })).toHaveValue('600');
  expect(await writeCalls(page, 'preview_disk_operation')).toHaveLength(0); expect(await writeCalls(page, 'apply_disk_operation')).toHaveLength(0);
});

test('closing a popup discards a delayed resize assessment', async ({ page }) => {
  await mockNative(page, { holdResize: true }); await diskTools(page);
  await page.getByRole('group', { name: 'Disk 3 partition map', exact: true }).getByRole('button', { name: /UI test data/ }).click();
  const dialog = page.getByRole('dialog'); await expect(dialog.getByText('Checking Windows resize limits…', { exact: true })).toBeVisible();
  await expect(dialog.getByRole('slider', { name: 'Right partition edge', exact: true })).toBeDisabled();
  await page.keyboard.press('Escape'); await page.evaluate(() => (window as MockWindow).__SYSCTRL_UI_TEST__.finishResize!());
  await expect(dialog).toHaveCount(0); expect(await writeCalls(page, 'preview_disk_operation')).toHaveLength(0);
});

async function prepareRecoveryUi(page: Page, options: { preparationFailure?: boolean; scheduleFailure?: boolean } = {}) {
  await mockNative(page, { recoveryVm: true, ...options }); await diskTools(page);
  const panel = page.getByRole('region', { name: 'Pending partition changes' });
  await panel.getByRole('group', { name: 'Proposed disk layout' }).getByRole('button').first().click();
  await page.getByLabel('Popup partition size (MiB)', { exact: true }).fill('400');
  await page.getByRole('button', { name: 'Add pending change' }).click();
  await panel.getByRole('button', { name: 'Review pending changes' }).click();
  await expect(panel.getByRole('button', { name: 'Prepare recovery environment' })).toBeDisabled();
  await page.getByLabel('Recovery storage', { exact: true }).selectOption({ index: 1 });
  await page.getByLabel('Verified WinPE base folder').fill('S:\\WinPE');
  await page.getByLabel('Native recovery worker path').fill('S:\\worker.exe');
  await page.getByRole('checkbox', { name: /I understand that interruption/ }).check();
  await page.getByRole('button', { name: 'Prepare recovery environment' }).click();
  await expect(page.getByRole('heading', { name: options.preparationFailure ? 'Recovery job: preparing' : 'Recovery job: prepared' })).toBeVisible();
  if (!options.preparationFailure) {
    // Preparation and scheduling approve different immutable reviews. The new
    // review must require a fresh acknowledgement before accepting confirmation.
    await expect(page.getByRole('checkbox', { name: /I understand that interruption/ })).not.toBeChecked();
  }
  return panel;
}
test('recovery scheduling uses the prepared immutable review and exact confirmation', async ({ page }) => {
  const panel = await prepareRecoveryUi(page);
  await expect(panel.getByRole('button', { name: 'Undo last change' })).toBeDisabled();
  await expect(page.getByRole('button', { name: 'Apply and restart' })).toBeDisabled();
  await page.getByRole('checkbox', { name: /I understand that interruption/ }).check();
  const confirmation = page.getByLabel('Type APPLY VMREVIEW to confirm this exact batch');
  await confirmation.fill('APPLY'); await expect(page.getByRole('button', { name: 'Apply and restart' })).toBeDisabled();
  await confirmation.fill('APPLY VMREVIEW'); await page.getByRole('button', { name: 'Apply and restart' }).click();
  await expect(page.getByRole('heading', { name: 'Recovery job: scheduled' })).toBeVisible();
  const calls = await writeCalls(page, 'schedule_disk_batch'); expect(calls).toHaveLength(1);
  expect(calls[0].args).toEqual({ planId: 'ui-reviewed-ready', confirmation: 'APPLY VMREVIEW', acknowledgeBackupWarning: true });
  expect(await writeCalls(page, 'apply_disk_operation')).toHaveLength(0);
});
test('cancellation before recovery execution unlocks the draft without scheduling', async ({ page }) => {
  const panel = await prepareRecoveryUi(page);
  await page.getByRole('button', { name: 'Cancel recovery job before execution' }).click();
  await expect(page.getByRole('heading', { name: 'Recovery job: cancelled' })).toBeVisible();
  await expect(panel.getByRole('button', { name: 'Undo last change' })).toBeEnabled();
  expect(await writeCalls(page, 'schedule_disk_batch')).toHaveLength(0);
});
test('an expired prepared review cannot schedule a recovery restart', async ({ page }) => {
  await page.clock.install(); await prepareRecoveryUi(page);
  await page.getByRole('checkbox', { name: /I understand that interruption/ }).check();
  await page.getByLabel('Type APPLY VMREVIEW to confirm this exact batch').fill('APPLY VMREVIEW');
  await page.clock.fastForward(600001);
  await expect(page.getByText('This review expired.', { exact: false })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Apply and restart' })).toBeDisabled();
  expect(await writeCalls(page, 'schedule_disk_batch')).toHaveLength(0);
});

test('failed recovery scheduling reloads durable status and keeps the draft locked until cancellation', async ({ page }) => {
  const panel = await prepareRecoveryUi(page, { scheduleFailure: true });
  await page.getByRole('checkbox', { name: /I understand that interruption/ }).check();
  await page.getByLabel('Type APPLY VMREVIEW to confirm this exact batch').fill('APPLY VMREVIEW');
  await page.getByRole('button', { name: 'Apply and restart' }).click();
  await expect(page.getByRole('heading', { name: 'Recovery job: failed' })).toBeVisible();
  await expect(page.getByRole('alert')).toContainText('Cancel this job');
  await expect(page.getByRole('button', { name: 'Apply and restart' })).toBeDisabled();
  await expect(panel.getByRole('button', { name: 'Undo last change' })).toBeDisabled();
  expect(await writeCalls(page, 'schedule_disk_batch')).toHaveLength(1);
  await page.getByRole('button', { name: 'Cancel recovery job before execution' }).click();
  await expect(panel.getByRole('button', { name: 'Undo last change' })).toBeEnabled();
});

test('failed scratch preparation exposes the reserved job for cancellation without an app restart', async ({ page }) => {
  const panel = await prepareRecoveryUi(page, { preparationFailure: true });
  await expect(page.getByRole('alert')).toContainText('Scratch reservation failed');
  await expect(panel.getByRole('button', { name: 'Undo last change' })).toBeDisabled();
  await expect(page.getByRole('button', { name: 'Apply and restart' })).toBeDisabled();
  expect(await writeCalls(page, 'schedule_disk_batch')).toHaveLength(0);
  await page.getByRole('button', { name: 'Cancel recovery job before execution' }).click();
  await expect(panel.getByRole('button', { name: 'Undo last change' })).toBeEnabled();
});
