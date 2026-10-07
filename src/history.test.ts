import { describe, expect, it } from 'vitest';
import { HistoryStore, chartSegments, snapshotMetrics } from './history';
import { demoSnapshot } from './demo';
describe('session history', () => {
  it('preserves unknown readings and genuine zero', () => {
    const h = new HistoryStore(3); h.add('cpu', { time: 1, value: 0 }); h.add('cpu', { time: 2, value: null }); h.add('cpu', { time: 3, value: NaN });
    expect(h.points('cpu').map(p => p.value)).toEqual([0, null, null]);
  });
  it('bounds memory and keeps points in chronological order', () => {
    const h = new HistoryStore(3); for (let i = 1; i <= 6; i++) h.add('cpu', { time: i, value: i });
    expect(h.points('cpu').map(p => p.time)).toEqual([4, 5, 6]); expect(h.points('cpu', 5)).toHaveLength(2);
  });
  it('ignores duplicate and out-of-order cached samples', () => {
    const h = new HistoryStore(); h.add('x', { time: 10, value: 5 }); h.add('x', { time: 10, value: 8 }); h.add('x', { time: 9, value: 7 }); expect(h.points('x')).toHaveLength(1);
  });
  it('breaks paths across missing values and long collection interruptions', () => {
    expect(chartSegments([{ time: 0, value: 1 }, { time: 1000, value: null }, { time: 2000, value: 5 }, { time: 8000, value: 7 }], 0, 8000, 100)).toHaveLength(3);
  });
  it('places points using timestamps rather than their array positions', () => {
    expect(chartSegments([{ time: 2000, value: 50 }], 0, 10000, 100)).toEqual(['M120.0,60.0']);
  });
  it('retains narrow spikes when downsampling an hour of data', () => {
    const points = Array.from({ length: 3600 }, (_, i) => ({ time: i * 1000, value: i === 1701 ? 100 : 10 }));
    const paths = chartSegments(points, 0, 3600000, 100);
    expect(paths).toHaveLength(1); expect(paths[0]).toContain(',0.0');
    expect(paths[0].split(' L').length).toBeLessThan(1000);
  });
  it('bounds the number of device series as well as the points', () => {
    const h = new HistoryStore(3, 2); h.add('a', { time: 1, value: 1 }); h.add('b', { time: 1, value: 2 }); h.add('c', { time: 1, value: 3 });
    expect(h.points('a')).toEqual([]); expect(h.points('b')).toHaveLength(1); expect(h.points('c')).toHaveLength(1);
  });
  it('preserves genuine zero disk activity and unknown network activity', () => {
    const s = demoSnapshot(1000); s.disks[0].read_rate_mbps = 0; s.networks[0].received_bytes_per_sec = null;
    const metrics = snapshotMetrics(s);
    expect(metrics.find(m => m.key === `${s.disks[0].id}:read`)?.value).toBe(0);
    expect(metrics.find(m => m.key === `${s.networks[0].id}:receive`)?.value).toBeNull();
  });
  it('keeps a gap when a device disappears and releases entirely empty buffers', () => {
    const h = new HistoryStore(3); const s = demoSnapshot(1000); const key = `${s.gpus[0].id}:usage`; h.addSnapshot(s);
    s.gpus = [];
    for (const time of [2000, 3000]) { s.timestamp_ms = time; h.addSnapshot(s); }
    expect(h.points(key).map(p => p.value)).toEqual([expect.any(Number), null, null]);
    s.timestamp_ms = 4000; h.addSnapshot(s); expect(h.points(key)).toEqual([]);
  });

  it('connects normal five-second disk samples while preserving genuine gaps', () => {
    const normal = [{ time: 0, value: 1 }, { time: 5000, value: 5 }, { time: 10000, value: 3 }];
    expect(chartSegments(normal, 0, 10000, 100, 600, 120, 6500)).toHaveLength(1);
    expect(chartSegments([...normal, { time: 18000, value: 4 }], 0, 18000, 100, 600, 120, 6500)).toHaveLength(2);
    expect(chartSegments([normal[0], { time: 3000, value: null }, normal[1]], 0, 10000, 100, 600, 120, 6500)).toHaveLength(2);
  });

});
