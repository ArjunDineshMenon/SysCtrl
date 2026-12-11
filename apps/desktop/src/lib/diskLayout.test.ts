import { describe, expect, it } from 'vitest';
import { MiB, onlineResizeRange, resizeWindow, spaceRoute } from './diskLayout';
import type { DiskDevice, DiskPartition, DiskResizeAssessment } from '@sysctrl/shared/types';

function partition(id: string, start: number, size: number): DiskPartition {
  return { id, number: Number(id), offset_bytes: start * MiB, size_bytes: size * MiB, drive_letter: null, label: id, filesystem: 'NTFS', free_bytes: null, volume_id: id, gpt_type: null, mbr_type: 0, is_boot: false, is_system: false, is_hidden: false, is_read_only: false, is_offline: false, is_active: false, health_status: 'Healthy', encryption_status: 'unencrypted', is_data: true, min_size_bytes: null, max_size_bytes: null, readonly_reason: null };
}
function disk(partitions: DiskPartition[], gaps: [number, number][]): DiskDevice {
  return { id: 'fixture', number: 0, name: 'Fixture only', serial: null, partition_style: 'GPT', bus_type: 'File Backed Virtual', size_bytes: 1024 * MiB, largest_free_extent: 0, is_boot: false, is_system: false, is_read_only: false, is_offline: false, is_clustered: false, status: 'Healthy', readonly_reason: null, partitions, unallocated_ranges: gaps.map(([start, size]) => ({ offset_bytes: start * MiB, size_bytes: size * MiB })) };
}

describe('partition editor geometry', () => {
  it('includes only adjacent gaps in the resize window', () => {
    const p = partition('1', 201, 300), d = disk([p, partition('2', 501, 100)], [[1, 200], [601, 422]]);
    expect(resizeWindow(d, p)).toEqual({ start: MiB, end: 501 * MiB });
  });
  it('routes a right-hand gap by moving nearest partitions first, even when moves overlap', () => {
    const a = partition('1', 1, 500), b = partition('2', 501, 300), c = partition('3', 801, 100);
    const route = spaceRoute(disk([a, b, c], [[901, 122]]), a, 901 * MiB)!;
    expect(route.steps.map(s => [s.partitionId, s.from / MiB, s.to / MiB])).toEqual([['3', 801, 923], ['2', 501, 623]]);
    expect(route.gapOffset).toBe(501 * MiB); expect(route.gapSize).toBe(122 * MiB); expect(route.requiresRelocation).toBe(true);
  });
  it('routes a left-hand gap in the opposite order and requires target relocation', () => {
    const a = partition('1', 123, 100), b = partition('2', 223, 300), target = partition('3', 523, 500);
    const route = spaceRoute(disk([a, b, target], [[1, 122]]), target, MiB)!;
    expect(route.steps.map(s => [s.partitionId, s.to / MiB])).toEqual([['1', 1], ['2', 101]]);
    expect(route.gapOffset).toBe(401 * MiB); expect(route.side).toBe('left'); expect(route.requiresRelocation).toBe(true);
  });
  it('does not label an adjacent left gap as an online Windows extension', () => {
    const target = partition('1', 123, 900), route = spaceRoute(disk([target], [[1, 122]]), target, MiB)!;
    expect(route.steps).toEqual([]); expect(route.requiresRelocation).toBe(true);
  });
  it('keeps protected blockers visible rather than deleting them', () => {
    const a = partition('1', 1, 500), recovery = { ...partition('2', 501, 100), is_data: false, readonly_reason: 'Recovery partition' };
    expect(spaceRoute(disk([a, recovery], [[601, 422]]), a, 601 * MiB)?.steps[0].protection).toBe('Recovery partition');
  });
  it('rejects ambiguous, overlapping, sparse and out-of-disk layouts', () => {
    const a = partition('1', 1, 500), b = partition('2', 501, 100);
    const cases = [disk([a, { ...b, id: '1' }], [[601, 422]]), disk([a, partition('2', 400, 201)], [[601, 422]]), disk([a, partition('2', 502, 99)], [[601, 422]]), disk([a, b], [[601, 423]]), disk([a, b], [[600, 423]])];
    for (const d of cases) expect(spaceRoute(d, a, d.unallocated_ranges[0].offset_bytes)).toBeNull();
  });
  it('uses native bounds and rejects stale or blocked resize assessments', () => {
    const p = partition('1', 1, 500);
    const assessment: DiskResizeAssessment = { disk_id: 'fixture', partition_id: p.id, current_size_bytes: p.size_bytes, min_size_bytes: 200 * MiB + 512, max_size_bytes: 1022 * MiB + 512, expandable_bytes: 0, non_adjacent_free_bytes: 0, explanation: '', blocked_reason: null };
    expect(onlineResizeRange(p, assessment)).toEqual({ min: 201, max: 1022 });
    expect(onlineResizeRange(p, { ...assessment, current_size_bytes: 499 * MiB })).toBeNull();
    expect(onlineResizeRange(p, { ...assessment, blocked_reason: 'Encrypted' })).toBeNull();
    expect(onlineResizeRange(p, { ...assessment, max_size_bytes: 100 * MiB })).toBeNull();
  });
});
