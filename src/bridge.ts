import { invoke, isTauri } from '@tauri-apps/api/core';
import type { Capabilities, Settings } from './types';
import { defaultSettings } from './types';
import { demoProcesses, demoSpecs } from './demo';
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
    get_capabilities: { platform: 'linux', experimental: false, fan_control: false, gpu_sensors: true, updates_configured: false, metrics_status: 'disabled', settings_warning: null, tray_available: false } satisfies Capabilities,
    get_process_list: demoProcesses, get_alert_history: [],
    get_diagnostic_report: { app_version: '0.2.0', platform: 'demo', demo: true, summary: 'Synthetic preview. No hardware information collected.' },
  };
  if (name === 'save_settings') { localStorage.setItem('sysctrl-demo-settings-v1', JSON.stringify(args?.settings as Settings)); return undefined as T; }
  if (name === 'open_support') throw new Error('Support links open from the desktop app. The donation website is awaiting configuration.');
  if (!(name in values)) throw new Error('This action is available in the desktop app.');
  return values[name] as T;
}
