import type { Snapshot, Specs, ProcessReading } from '@sysctrl/shared/types';
// Synthetic readings are opt-in and always prominently labeled.
export function demoSnapshot(now = Date.now()): Snapshot {
  const wave = (offset: number) => (Math.sin(now / 12000 + offset) + 1) / 2;
  return { timestamp_ms: now, demo: true,
    cpu: { usage_percent: 12 + wave(0) * 26, temp_celsius: 42 + wave(0) * 16, freq_mhz: 2800 + Math.round(wave(0) * 1200), core_count: 16, cores: Array.from({length: 16}, (_, index) => ({ index, usage_percent: 8 + wave(index / 3) * 36, freq_mhz: 3800 })) },
    ram: { used_mb: 11600, total_mb: 32768, percent: 35.4, model: null, speed_mhz: null },
    gpus: [{ id: 'gpu:demo', name: 'NVIDIA GeForce RTX 4070', usage_percent: 8 + wave(1) * 16, temp_celsius: 39 + wave(1) * 8, clock_mhz: 2100, is_integrated: false, vram_used_mb: 2180, vram_total_mb: 12288, vram_type: null }, { id: 'gpu:demo:integrated', name: 'AMD Radeon Graphics', usage_percent: 2 + wave(2) * 8, temp_celsius: null, clock_mhz: 400, is_integrated: true, vram_used_mb: null, vram_total_mb: null, vram_type: null }],
    fans: [{ id: 'fan:demo:cpu', label: 'CPU fan', rpm: 1120 + Math.round(wave(0) * 180), percent: 40, writable: false }, { id: 'fan:demo:case', label: 'Case fan', rpm: 860, percent: 32, writable: false }],
    disks: [{ id: 'disk:demo:root', device: '/dev/nvme0n1p2', model: 'Samsung SSD 980 PRO', mount: '/', total_bytes: 1_000_000_000_000, used_bytes: 382_000_000_000, read_rate_mbps: wave(2) * 3.6, write_rate_mbps: wave(3) * 1.2 }],
    networks: [{ id: 'network:demo', name: 'enp4s0', received_bytes_per_sec: wave(4) * 980000, transmitted_bytes_per_sec: wave(2) * 68000 }], batteries: [],
    collectors: ['cpu', 'gpu:demo', 'gpu:demo:integrated', 'fans', 'disks', 'telemetry'].map(id => ({ id, sampled_at_ms: now, status: 'available', message: null })) };
}
export const demoSpecs: Specs = {
  host: { hostname: 'Desktop', distro: 'Ubuntu', distro_version: '24.04 LTS', kernel: '6.8.0', arch: 'x86_64' },
  board: { vendor: 'ASUS', model: 'ProArt B650-CREATOR', bios_version: '2613', bios_date: '2025-04-09' },
  cpu: { model_name: 'AMD Ryzen 7 7700X', physical_cores: 8, logical_threads: 16, base_clock_mhz: null, max_clock_mhz: 5400, cache_l3_mb: null },
  ram: { total_mb: 32768, type: null, speed_mhz: null, slots_used: null, slots_total: null },
  disks: [{ device: '/dev/nvme0n1p2', model: 'Samsung SSD 980 PRO', mount: '/', total_bytes: 1_000_000_000_000, disk_type: 'SSD' }],
};
export const demoProcesses: ProcessReading[] = [
  { pid: 3182, start_time: 1000, can_terminate: true, name: 'firefox', user: null, cpu_percent: 8.2, memory_mb: 1248, state: 'Run' },
  { pid: 4421, start_time: 1000, can_terminate: true, name: 'code', user: null, cpu_percent: 3.4, memory_mb: 642, state: 'Sleep' },
  { pid: 2780, start_time: 1000, can_terminate: true, name: 'gnome-shell', user: null, cpu_percent: 1.9, memory_mb: 286, state: 'Sleep' },
  { pid: 5162, start_time: 1000, can_terminate: false, name: 'sysctrl', user: null, cpu_percent: 0.4, memory_mb: 118, state: 'Run' },
  { pid: 1, start_time: 1000, can_terminate: false, name: 'systemd', user: null, cpu_percent: 0, memory_mb: 14, state: 'Sleep' },
];
