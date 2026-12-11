import type { Snapshot } from '@sysctrl/shared/types';
export interface Point { time: number; value: number | null }
export interface Metric { key: string; label: string; unit: string; max?: number; maxGapMs?: number; color: string; value: number | null; time: number; group: 'processor' | 'memory' | 'graphics' | 'storage' | 'network' }
export function snapshotMetrics(s: Snapshot): Metric[] {
  const at = (id: string) => s.collectors.find(c => c.id === id)?.sampled_at_ms ?? s.timestamp_ms;
  const metrics: Metric[] = [
    { key: 'cpu:usage', group: 'processor', label: 'CPU usage', unit: '%', max: 100, color: 'blue', value: s.cpu.usage_percent, time: at('cpu') },
    { key: 'cpu:temp', group: 'processor', label: 'CPU temperature', unit: '°C', max: 120, color: 'orange', value: s.cpu.temp_celsius, time: at('cpu') },
    { key: 'cpu:clock', group: 'processor', label: 'CPU frequency', unit: 'MHz', color: 'blue', value: s.cpu.freq_mhz, time: at('cpu') },
    { key: 'ram:usage', group: 'memory', label: 'Memory usage', unit: '%', max: 100, color: 'purple', value: s.ram.percent, time: at('telemetry') },
  ];
  for (const g of s.gpus) {
    metrics.push({ key: `${g.id}:usage`, group: 'graphics', label: `${g.name} · Usage`, unit: '%', max: 100, color: 'green', value: g.usage_percent, time: at(g.id) },
      { key: `${g.id}:temp`, group: 'graphics', label: `${g.name} · Temperature`, unit: '°C', max: 120, color: 'orange', value: g.temp_celsius, time: at(g.id) });
  }
  for (const d of s.disks) metrics.push(
    { key: `${d.id}:usage`, group: 'storage', maxGapMs: 6500, label: `${d.mount || d.device} · Space used`, unit: '%', max: 100, color: 'blue', value: d.total_bytes ? d.used_bytes / d.total_bytes * 100 : null, time: at('disks') },
    { key: `${d.id}:read`, group: 'storage', maxGapMs: 6500, label: `${d.mount || d.device} · Reading`, unit: ' MB/s', color: 'blue', value: d.read_rate_mbps, time: at('disks') },
    { key: `${d.id}:write`, group: 'storage', maxGapMs: 6500, label: `${d.mount || d.device} · Writing`, unit: ' MB/s', color: 'purple', value: d.write_rate_mbps, time: at('disks') });
  for (const n of s.networks) metrics.push(
    { key: `${n.id}:receive`, group: 'network', label: `${n.name} · Receiving`, unit: ' KiB/s', color: 'blue', value: n.received_bytes_per_sec == null ? null : n.received_bytes_per_sec / 1024, time: at('telemetry') },
    { key: `${n.id}:send`, group: 'network', label: `${n.name} · Sending`, unit: ' KiB/s', color: 'purple', value: n.transmitted_bytes_per_sec == null ? null : n.transmitted_bytes_per_sec / 1024, time: at('telemetry') });
  return metrics;
}
export class HistoryStore {
  private buffers = new Map<string, { points: Point[]; index: number; lastTime: number; known: number }>();
  constructor(private readonly capacity = 3600, private readonly maxSeries = 96) {}
  add(key: string, point: Point) {
    let buffer = this.buffers.get(key);
    if (!buffer) {
      if (this.buffers.size >= this.maxSeries) this.buffers.delete(this.buffers.keys().next().value!);
      buffer = { points: [], index: 0, lastTime: -1, known: 0 };
    }
    if (point.time <= buffer.lastTime) return;
    const value = point.value !== null && Number.isFinite(point.value) ? point.value : null;
    if (buffer.points.length < this.capacity) buffer.points.push({ ...point, value });
    else { if (buffer.points[buffer.index].value !== null) buffer.known--; buffer.points[buffer.index] = { ...point, value }; buffer.index = (buffer.index + 1) % this.capacity; }
    if (value !== null) buffer.known++;
    buffer.lastTime = point.time; this.buffers.set(key, buffer);
  }
  addSnapshot(snapshot: Snapshot) {
    const active = new Set<string>();
    for (const m of snapshotMetrics(snapshot).slice(0, this.maxSeries)) {
      active.add(m.key);
      this.add(m.key, { time: m.value === null ? snapshot.timestamp_ms : m.time, value: m.value });
    }
    // A disappearing device leaves a gap. Empty buffers are discarded without scanning all their points.
    for (const key of this.buffers.keys()) {
      if (!active.has(key)) this.add(key, { time: snapshot.timestamp_ms, value: null });
      const buffer = this.buffers.get(key)!;
      if (buffer.known === 0) this.buffers.delete(key);
    }
  }
  points(key: string, since = 0): Point[] {
    const b = this.buffers.get(key); if (!b) return [];
    const points = b.points.length === this.capacity ? [...b.points.slice(b.index), ...b.points.slice(0, b.index)] : b.points;
    return points.filter(p => p.time >= since);
  }
}
export function chartSegments(points: Point[], start: number, end: number, max: number, width = 600, height = 120, maxGapMs = 3500): string[] {
  const groups: Point[][] = []; let segment: Point[] = []; let previous: number | null = null;
  for (const point of points) {
    if (point.value === null || (previous !== null && point.time - previous > maxGapMs)) { if (segment.length) groups.push(segment); segment = []; }
    if (point.value !== null) segment.push(point);
    previous = point.time;
  }
  if (segment.length) groups.push(segment);
  return groups.map(group => {
    // Preserve extrema within each pixel bucket while bounding SVG work on long views.
    const reduced: Point[] = [];
    const bucketSize = Math.max(1, Math.ceil(group.length / Math.max(1, width / 2)));
    for (let i = 0; i < group.length; i += bucketSize) {
      const bucket = group.slice(i, i + bucketSize);
      const min = bucket.reduce((a, b) => (a.value ?? Infinity) <= (b.value ?? Infinity) ? a : b);
      const high = bucket.reduce((a, b) => (a.value ?? -Infinity) >= (b.value ?? -Infinity) ? a : b);
      for (const p of [...new Set([bucket[0], min, high, bucket[bucket.length - 1]])].sort((a, b) => a.time - b.time)) reduced.push(p);
    }
    return reduced.map((point, i) => {
      const x = Math.max(0, Math.min(width, (point.time - start) / Math.max(1, end - start) * width));
      const y = height - Math.max(0, Math.min(1, point.value! / max)) * height;
      return `${i ? ' L' : 'M'}${x.toFixed(1)},${y.toFixed(1)}`;
    }).join('');
  });
}
