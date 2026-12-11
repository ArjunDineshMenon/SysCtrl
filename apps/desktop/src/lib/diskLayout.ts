import type { DiskDevice, DiskPartition, DiskResizeAssessment } from '@sysctrl/shared/types';

export const MiB = 1024 * 1024;
export const partitionName = (p: DiskPartition) => `${p.drive_letter ? `${p.drive_letter}: ` : ''}${p.label || `Partition ${p.number}`}`;

export function resizeWindow(disk: DiskDevice, p: DiskPartition) {
  const end = p.offset_bytes + p.size_bytes;
  const before = disk.unallocated_ranges.find(gap => gap.offset_bytes + gap.size_bytes === p.offset_bytes);
  const after = disk.unallocated_ranges.find(gap => gap.offset_bytes === Math.ceil(end / MiB) * MiB);
  return { start: before?.offset_bytes ?? p.offset_bytes, end: after ? after.offset_bytes + after.size_bytes : end };
}

export function onlineResizeRange(p: DiskPartition, assessment: DiskResizeAssessment | null) {
  if (!assessment || assessment.blocked_reason || assessment.min_size_bytes == null || assessment.max_size_bytes == null || assessment.partition_id !== p.id || assessment.current_size_bytes !== p.size_bytes) return null;
  const min = Math.ceil(assessment.min_size_bytes / MiB);
  const max = Math.floor(assessment.max_size_bytes / MiB);
  return Number.isSafeInteger(min) && Number.isSafeInteger(max) && min >= 32 && min <= max ? { min, max } : null;
}

export interface SpaceMoveStep { partitionId: string; name: string; from: number; to: number; size: number; protection: string | null }
export interface SpaceRoute { steps: SpaceMoveStep[]; side: 'left' | 'right'; gapOffset: number; gapSize: number; requiresRelocation: boolean }

// Geometry only: this does not schedule a reboot, authorize a write or move data.
// A gap changes position when each intervening partition moves into it.
export function spaceRoute(disk: DiskDevice, target: DiskPartition, extentOffset: number): SpaceRoute | null {
  const whole = (n: number) => Number.isSafeInteger(n) && n >= 0;
  if (!whole(disk.size_bytes) || disk.readonly_reason || disk.partitions.filter(p => p.id === target.id).length !== 1 || disk.unallocated_ranges.filter(gap => gap.offset_bytes === extentOffset).length !== 1) return null;
  const sorted = [...disk.partitions].sort((a, b) => a.offset_bytes - b.offset_bytes);
  if (new Set(sorted.map(p => p.id)).size !== sorted.length || sorted.some((p, index) => !whole(p.offset_bytes) || !whole(p.size_bytes) || p.size_bytes === 0 || !whole(p.offset_bytes + p.size_bytes) || p.offset_bytes + p.size_bytes > disk.size_bytes || index > 0 && sorted[index - 1].offset_bytes + sorted[index - 1].size_bytes > p.offset_bytes)) return null;
  const gap = disk.unallocated_ranges.find(range => range.offset_bytes === extentOffset);
  if (!gap || !disk.partitions.some(p => p.id === target.id)) return null;
  if (!whole(gap.offset_bytes) || !whole(gap.size_bytes) || gap.size_bytes === 0 || !whole(gap.offset_bytes + gap.size_bytes) || gap.offset_bytes < MiB || gap.offset_bytes + gap.size_bytes > disk.size_bytes - MiB || sorted.some(p => p.offset_bytes < gap.offset_bytes + gap.size_bytes && p.offset_bytes + p.size_bytes > gap.offset_bytes)) return null;
  const targetEnd = target.offset_bytes + target.size_bytes;
  const gapEnd = gap.offset_bytes + gap.size_bytes;
  const side = gap.offset_bytes >= targetEnd ? 'right' : gapEnd <= target.offset_bytes ? 'left' : null;
  if (!side) return null;
  const between = disk.partitions.filter(p => side === 'right'
    ? p.offset_bytes >= targetEnd && p.offset_bytes + p.size_bytes <= gap.offset_bytes
    : p.offset_bytes >= gapEnd && p.offset_bytes + p.size_bytes <= target.offset_bytes)
    .sort((a, b) => side === 'right' ? b.offset_bytes - a.offset_bytes : a.offset_bytes - b.offset_bytes);
  let freeStart = gap.offset_bytes;
  let freeEnd = gapEnd;
  const steps: SpaceMoveStep[] = [];
  for (const p of between) {
    // Refuse sparse routes rather than pretending intervening gaps are data.
    if (side === 'right' ? p.offset_bytes + p.size_bytes !== freeStart : p.offset_bytes !== freeEnd) return null;
    const to = side === 'right' ? p.offset_bytes + gap.size_bytes : p.offset_bytes - gap.size_bytes;
    if (to < MiB || to + p.size_bytes > disk.size_bytes - MiB) return null;
    steps.push({ partitionId: p.id, name: partitionName(p), from: p.offset_bytes, to, size: p.size_bytes, protection: p.readonly_reason || (!p.is_data || p.is_boot || p.is_system || p.is_active ? 'Protected or Windows partition' : null) });
    freeStart = side === 'right' ? p.offset_bytes : to + p.size_bytes;
    freeEnd = freeStart + gap.size_bytes;
  }
  if (side === 'right' ? freeStart !== targetEnd : freeEnd !== target.offset_bytes) return null;
  return { steps, side, gapOffset: freeStart, gapSize: gap.size_bytes, requiresRelocation: steps.length > 0 || side === 'left' };
}
