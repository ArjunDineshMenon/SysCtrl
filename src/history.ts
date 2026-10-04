import type { Snapshot } from './types';
export interface Point { time: number; value: number | null }
export interface Metric { key: string; label: string; unit: string; max?: number; color: string; value: number | null; time: number }
export function snapshotMetrics(s: Snapshot): Metric[] {
  const at = (id: string) => s.collectors.find(c => c.id === id)?.sampled_at_ms ?? s.timestamp_ms;
  const metrics: Metric[] = [
    { key: 'cpu:usage', label: 'CPU usage', unit: '%', max: 100, color: 'blue', value: s.cpu.usage_percent, time: at('cpu') },
    { key: 'cpu:temp', label: 'CPU temperature', unit: '°C', max: 120, color: 'orange', value: s.cpu.temp_celsius, time: at('cpu') },
    { key: 'cpu:clock', label: 'CPU frequency', unit: 'MHz', color: 'blue', value: s.cpu.freq_mhz, time: at('cpu') },
    { key: 'ram:usage', label: 'Memory usage', unit: '%', max: 100, color: 'purple', value: s.ram.percent, time: at('telemetry') },
  ];
  for (const g of s.gpus) {
    metrics.push({ key: `${g.id}:usage`, label: `${g.name} · Usage`, unit: '%', max: 100, color: 'green', value: g.usage_percent, time: at(g.id) },
      { key: `${g.id}:temp`, label: `${g.name} · Temperature`, unit: '°C', max: 120, color: 'orange', value: g.temp_celsius, time: at(g.id) });
  }
  for (const d of s.disks) metrics.push({ key: `${d.id}:usage`, label: `${d.mount || d.device} · Storage`, unit: '%', max: 100, color: 'blue', value: d.total_bytes ? d.used_bytes / d.total_bytes * 100 : null, time: at('disks') });
  return metrics;
}
export class HistoryStore {
  private buffers = new Map<string, { points: Point[]; index: number; lastTime: number }>();
  constructor(private readonly capacity = 3600) {}
  add(key: string, point: Point) {
    const buffer = this.buffers.get(key) ?? { points: [], index: 0, lastTime: -1 };
    if (point.time <= buffer.lastTime) return;
    const value = point.value !== null && Number.isFinite(point.value) ? point.value : null;
    if (buffer.points.length < this.capacity) buffer.points.push({ ...point, value });
    else { buffer.points[buffer.index] = { ...point, value }; buffer.index = (buffer.index + 1) % this.capacity; }
    buffer.lastTime = point.time; this.buffers.set(key, buffer);
  }
  addSnapshot(snapshot: Snapshot) {
    const active = new Set<string>();
    for (const m of snapshotMetrics(snapshot)) {
      active.add(m.key);
      this.add(m.key, { time: m.value === null ? snapshot.timestamp_ms : m.time, value: m.value });
    }
    // Disappearing devices retain a visible gap, never an indefinitely held value.
    for (const key of this.buffers.keys()) {
      if (!active.has(key)) this.add(key, { time: snapshot.timestamp_ms, value: null });
      const buffer = this.buffers.get(key)!;
      const points = this.points(key); if (points.length && points.every(p => p.value === null)) this.buffers.delete(key);
      if (snapshot.timestamp_ms - buffer.lastTime > 3_600_000) this.buffers.delete(key);
    }
  }
  points(key: string, since = 0): Point[] {
    const b = this.buffers.get(key); if (!b) return [];
    const points = b.points.length === this.capacity ? [...b.points.slice(b.index), ...b.points.slice(0, b.index)] : b.points;
    return points.filter(p => p.time >= since);
  }
}
export function chartSegments(points: Point[], start: number, end: number, max: number, width = 600, height = 120): string[] {
  const groups: Point[][] = []; let segment: Point[] = []; let previous: number | null = null;
  for (const point of points) {
    if (point.value === null || (previous !== null && point.time - previous > 3500)) { if (segment.length) groups.push(segment); segment = []; }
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
