export interface CpuReading { usage_percent: number | null; temp_celsius: number | null; freq_mhz: number | null; core_count: number; cores: { index: number; usage_percent: number | null; freq_mhz: number | null }[] }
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
export interface Capabilities { platform: string; experimental: boolean; administrator: boolean; administrator_required: boolean; fan_control: boolean; gpu_sensors: boolean; updates_configured: boolean; metrics_status: string; settings_warning: string | null; tray_available: boolean; storage_analyzer: boolean; overclocking: boolean; undervolting: boolean; partition_writes: boolean }
export interface TuningRange { current_mhz: number; min_mhz: number; max_mhz: number }
export interface ScalarControl { current: number; min: number; max: number; step: number }
export interface GpuTuningDevice { device_id: string; name: string; power: { current_mw: number; default_mw: number; min_mw: number; max_mw: number } | null; graphics_offset: TuningRange | null; memory_offset: TuningRange | null; graphics_clock_mhz: number | null; memory_clock_mhz: number | null; graphics_lock_mhz: number[]; memory_lock_mhz: number[]; voltage_control: boolean; fan_control: false; voltage: ScalarControl | null; graphics_target: ScalarControl | null; unavailable_reasons: string[]; clock_voltage_write_reason: string | null }
export interface TuningStatus { platform: string; available: boolean; message: string | null; driver_version: string | null; devices: GpuTuningDevice[] }
export type TuningAction = { kind: 'power_limit'; milliwatts: number } | { kind: 'graphics_offset' | 'graphics_target'; mhz: number } | { kind: 'voltage_target'; millivolts: number } | { kind: 'graphics_lock' | 'memory_lock'; min_mhz: number; max_mhz: number } | { kind: 'reset_all' };
export interface TuningResult { device: GpuTuningDevice | null; changed: boolean; steps: { action: string; success: boolean; message: string }[]; message: string; requested: TuningAction; verified: boolean }
export interface CpuPolicy { cpu_id: string; scheme_id: string; groups: { setting_id: string; ac_mhz: number; dc_mhz: number }[] }
export interface CpuFeature { available: boolean; reason: string | null; evidence: string }
export interface CpuTuningStatus { platform: string; cpu_name: string; vendor: string; policy: CpuPolicy | null; frequency_cap: CpuFeature; overclocking: CpuFeature; undervolting: CpuFeature; can_restore: boolean; restore_reason: string | null; physical_validation: 'not_tested' | 'validated' }
export type CpuAction = { kind: 'frequency_cap'; ac_mhz: number; dc_mhz: number } | { kind: 'restore' };
export interface CpuTuningResult { requested: CpuPolicy; readback: CpuPolicy | null; accepted: boolean; verified: boolean; restored_after_failure: boolean; message: string }
export interface DiskPartition { id: string; number: number; offset_bytes: number; size_bytes: number; drive_letter: string | null; label: string | null; filesystem: string | null; free_bytes: number | null; volume_id: string | null; gpt_type: string | null; mbr_type: number; is_boot: boolean; is_system: boolean; is_hidden: boolean; is_read_only: boolean; is_offline: boolean; is_active: boolean; health_status: string; encryption_status: string; is_data: boolean; min_size_bytes: number | null; max_size_bytes: number | null; readonly_reason: string | null }
export interface DiskDevice { id: string; number: number; name: string; serial: string | null; partition_style: string; bus_type: string; size_bytes: number; largest_free_extent: number; is_boot: boolean; is_system: boolean; is_read_only: boolean; is_offline: boolean; is_clustered: boolean; status: string; readonly_reason: string | null; partitions: DiskPartition[]; unallocated_ranges: { offset_bytes: number; size_bytes: number }[] }
export interface DiskInventory { supported: boolean; elevated: boolean; disks: DiskDevice[]; notice: string | null }
export interface DiskResizeAssessment { disk_id: string; partition_id: string; current_size_bytes: number; min_size_bytes: number | null; max_size_bytes: number | null; expandable_bytes: number; non_adjacent_free_bytes: number; explanation: string; blocked_reason: string | null }
export interface DiskRequest { disk_id: string; partition_id: string | null; operation: 'resize' | 'create' | 'drive_letter' | 'format' | 'delete' | 'optimize' | 'check_filesystem' | 'rename'; size_bytes: number | null; offset_bytes: number | null; drive_letter: string | null; filesystem: 'NTFS' | 'exFAT' | null; label: string | null }
export interface DiskPlan { plan_id: number; expires_at_ms: number; request: DiskRequest; summary: string; warnings: string[]; confirmation_text: string }
export interface DiskApplyResult { message: string; warnings: string[]; inventory: DiskInventory }
export type DiskBatchEdit = { kind: 'resize'; partition_id: string; offset_bytes: number; size_bytes: number } | { kind: 'create'; draft_id: string; offset_bytes: number; size_bytes: number; label: string; drive_letter: string | null; filesystem: 'NTFS' } | { kind: 'extend_into'; partition_id: string; gap_offset_bytes: number };
export interface DiskDraft { schema_version: 1; baseline: DiskDevice; edits: DiskBatchEdit[] }
export interface DiskBatchStep { kind: 'move' | 'shrink' | 'grow' | 'create'; partition_id: string; from_offset_bytes: number; to_offset_bytes: number; from_size_bytes: number; to_size_bytes: number; description: string }
export interface DiskFilesystemLimit { partition_guid: string; minimum: number; maximum: number; current_size: number }
export interface DiskRecoveryReadiness { execution_scope: 'unavailable' | 'qemu_validation'; recovery_image_prepared: boolean; safe_storage_verified: boolean; blockers: string[] }
export interface DiskBatchPlan { plan_id: string | null; geometry_digest: string | null; expires_at_ms: number | null; filesystem_limits: DiskFilesystemLimit[]; recovery_readiness: DiskRecoveryReadiness; projected: DiskDevice; steps: DiskBatchStep[]; requires_recovery: boolean; can_schedule: boolean; blockers: string[]; confirmation_text: string }
export interface DiskRecoveryJob { state: 'unavailable' | 'preparing' | 'prepared' | 'scheduled' | 'running' | 'interrupted' | 'failed' | 'awaiting_windows_verification' | 'completed' | 'cancelled'; can_schedule: boolean; blockers: string[]; job_id: string | null; operation_index: number; operation_count: number; results: { index: number; verified: boolean; message: string }[]; error: string | null; writes_started: boolean; reviewed_plan: DiskBatchPlan | null }
export interface ProcessReading { pid: number; start_time: number; can_terminate: boolean; name: string; user: string | null; cpu_percent: number; memory_mb: number; state: string }
export interface AlertEvent { timestamp_ms: number; device_id: string; title: string; message: string }
export interface Host { hostname: string; distro: string; distro_version: string | null; kernel: string; arch: string }
export interface StorageItem { name: string; path: string; bytes: number; files: number; complete: boolean }
export interface StorageScan { scan_id: number; root: string; status: 'running' | 'complete' | 'cancelled' | 'limited' | 'failed'; started_at_ms: number; elapsed_ms: number; scanned_files: number; scanned_folders: number; visited_entries: number; total_bytes: number; skipped_links: number; skipped_other: number; inaccessible_entries: number; depth_limited: number; largest_files: StorageItem[]; largest_folders: StorageItem[]; message: string | null }
export interface Specs {
  host: Host; board: { vendor: string | null; model: string | null; bios_version: string | null; bios_date: string | null };
  cpu: { model_name: string | null; physical_cores: number | null; logical_threads: number | null; base_clock_mhz: number | null; max_clock_mhz: number | null; cache_l3_mb: number | null };
  ram: { total_mb: number | null; type: string | null; speed_mhz: number | null; slots_used: number | null; slots_total: number | null };
  disks: { device: string; model: string | null; mount: string | null; total_bytes: number; disk_type: string | null }[];
}
export const defaultSettings: Settings = { schema_version: 1, theme: 'system', close_to_tray: false, metrics_enabled: false, metrics_port: 9184, alerts: { cpu_temp_celsius: 85, gpu_temp_celsius: 90, disk_percent_full: 90, enabled: true } };
