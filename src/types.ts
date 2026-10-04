export interface CpuReading { usage_percent: number | null; temp_celsius: number | null; freq_mhz: number | null; core_count: number }
export interface GpuReading { id: string; name: string; usage_percent: number | null; temp_celsius: number | null; clock_mhz: number | null; is_integrated: boolean | null; vram_used_mb: number | null; vram_total_mb: number | null; vram_type: string | null }
export interface DiskReading { id: string; device: string; model: string | null; mount: string | null; total_bytes: number; used_bytes: number; read_rate_mbps: number | null; write_rate_mbps: number | null }
export interface Snapshot {
  timestamp_ms: number; demo: boolean; cpu: CpuReading; gpus: GpuReading[];
  ram: { used_mb: number; total_mb: number; percent: number | null; model: string | null; speed_mhz: number | null };
  fans: { id: string; label: string; rpm: number | null; percent: number | null; writable: boolean }[];
  disks: DiskReading[]; networks: { id: string; name: string; received_bytes_per_sec: number | null; transmitted_bytes_per_sec: number | null }[];
  batteries: { percent: number; state: string; health_percent: number | null; time_to_empty_secs: number | null }[];
  collectors: { id: string; sampled_at_ms: number | null; status: string; message: string | null }[];
}
export interface AlertThresholds { cpu_temp_celsius: number; gpu_temp_celsius: number; disk_percent_full: number; enabled: boolean }
export interface Settings { schema_version: number; theme: 'system' | 'light' | 'dark'; close_to_tray: boolean; metrics_enabled: boolean; metrics_port: number; alerts: AlertThresholds }
export interface Capabilities { platform: string; experimental: boolean; fan_control: boolean; gpu_sensors: boolean; updates_configured: boolean; metrics_status: string; settings_warning: string | null; tray_available: boolean }
export interface ProcessReading { pid: number; name: string; user: string | null; cpu_percent: number; memory_mb: number; state: string }
export interface AlertEvent { timestamp_ms: number; device_id: string; title: string; message: string }
export interface Host { hostname: string; distro: string; distro_version: string | null; kernel: string; arch: string }
export interface Specs {
  host: Host; board: { vendor: string | null; model: string | null; bios_version: string | null; bios_date: string | null };
  cpu: { model_name: string | null; physical_cores: number | null; logical_threads: number | null; base_clock_mhz: number | null; max_clock_mhz: number | null; cache_l3_mb: number | null };
  ram: { total_mb: number | null; type: string | null; speed_mhz: number | null; slots_used: number | null; slots_total: number | null };
  disks: { device: string; model: string | null; mount: string | null; total_bytes: number; disk_type: string | null }[];
}
export const defaultSettings: Settings = { schema_version: 1, theme: 'system', close_to_tray: false, metrics_enabled: false, metrics_port: 9184, alerts: { cpu_temp_celsius: 85, gpu_temp_celsius: 90, disk_percent_full: 90, enabled: true } };
