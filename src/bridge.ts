import { invoke, isTauri } from '@tauri-apps/api/core';
import type { Capabilities, Settings, StorageScan } from './types';
import { defaultSettings } from './types';
import { demoProcesses, demoSpecs } from './demo';
import { version } from '../package.json';
let demoScan: StorageScan | null = null;
export const desktop = isTauri();
export const demo = !desktop && new URLSearchParams(location.search).get('demo') === '1';
export function errorMessage(error: unknown): string {
  if (typeof error === 'object' && error && 'message' in error) return String(error.message);
  return typeof error === 'string' ? error : 'Something went wrong. Please try again.';
}
export async function command<T>(name: string, args?: Record<string, unknown>): Promise<T> {
  if (desktop) return invoke<T>(name, args);
  if (!demo) throw new Error('Open SysCtrl on your desktop to read your hardware. Use ?demo=1 for a labeled interface preview.');
  const saved = () => { try { const value = JSON.parse(localStorage.getItem('sysctrl-demo-settings-v1') || 'null'); return value?.schema_version === 1 ? value : defaultSettings; } catch { return defaultSettings; } };
  const values: Record<string, unknown> = {
    get_settings: saved(), get_system_specs: demoSpecs, get_host_info: demoSpecs.host,
    get_capabilities: { platform: 'windows', experimental: false, administrator: false, administrator_required: true, fan_control: false, gpu_sensors: true, updates_configured: false, metrics_status: 'disabled', settings_warning: null, tray_available: false, storage_analyzer: true, overclocking: false, undervolting: false, partition_writes: false } satisfies Capabilities,
    get_tuning_status: { platform: 'windows', available: false, message: 'GPU restoration checks require the desktop app. This preview cannot change hardware.', driver_version: null, devices: [] },
    get_cpu_tuning_status: { platform: 'windows', cpu_name: 'Example processor · synthetic data', vendor: 'Preview', policy: null, frequency_cap: { available: false, reason: 'The interface preview cannot read or change Windows power settings.', evidence: 'Synthetic interface preview.' }, overclocking: { available: false, reason: 'SysCtrl has no supported vendor integration for this control.', evidence: 'No licensed CPU write SDK is bundled.' }, undervolting: { available: false, reason: 'SysCtrl has no supported vendor integration for this control.', evidence: 'No licensed CPU write SDK is bundled.' }, can_restore: false, restore_reason: 'No real power settings exist in this preview.', physical_validation: 'not_tested' },
    get_disk_inventory: { supported: true, elevated: false, disks: [], notice: 'Physical disk management is available in the Windows desktop app. This preview cannot read or change your disks.' },
    get_disk_recovery_status: { state: 'unavailable', can_schedule: false, blockers: ['The interface preview cannot schedule a restart.'], job_id: null, operation_index: 0, operation_count: 0, writes_started: false, results: [], error: null, reviewed_plan: null },
    get_process_list: demoProcesses, get_alert_history: [], get_storage_scan: demoScan,
    get_diagnostic_report: { app_version: version, platform: 'demo', demo: true, summary: 'Synthetic preview. No hardware information collected.' },
  };
  if (name === 'start_storage_scan') {
    demoScan = { scan_id: 1, root: 'Example Downloads · synthetic data', status: 'complete', started_at_ms: Date.now(), elapsed_ms: 850, scanned_files: 213, scanned_folders: 8, visited_entries: 221, total_bytes: 6_442_450_944, skipped_links: 2, skipped_other: 0, inaccessible_entries: 1, depth_limited: 0,
      largest_folders: [{ name: 'Videos', path: 'Videos', bytes: 4_294_967_296, files: 12, complete: true }, { name: 'Projects', path: 'Projects', bytes: 1_073_741_824, files: 180, complete: true }],
      largest_files: [{ name: 'holiday.mp4', path: 'Videos/holiday.mp4', bytes: 2_147_483_648, files: 1, complete: true }, { name: 'archive.zip', path: 'archive.zip', bytes: 1_073_741_824, files: 1, complete: true }], message: 'Example results for interface preview. No folders were read.' };
    return demoScan as T;
  }
  if (name === 'end_process') throw new Error('Demo mode cannot end real processes.');
  if (name === 'cancel_storage_scan') return false as T;
  if (name === 'save_settings') { localStorage.setItem('sysctrl-demo-settings-v1', JSON.stringify(args?.settings as Settings)); return undefined as T; }
  if (name === 'open_support') throw new Error('Links open from the desktop app. This is an interface preview.');
  if (!(name in values)) throw new Error('This action is available in the desktop app.');
  return values[name] as T;
}
