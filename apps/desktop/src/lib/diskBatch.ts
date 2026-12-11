import { MiB, partitionName, spaceRoute } from './diskLayout';
import type { DiskBatchEdit, DiskBatchStep, DiskDevice, DiskDraft, DiskPartition } from '@sysctrl/shared/types';

export const draftKey = 'sysctrl-disk-draft-v1';
export const MAX_EDITS = 32;
const MAX_BYTES = 512_000;
const recoveryType = 'de94bba4-06d1-4d40-a16a-bfd50179d6ac';
const whole = (value: number) => Number.isSafeInteger(value) && value >= 0;
const aligned = (value: number) => whole(value) && value % MiB === 0;

// This is an editor model, never an authorization for a write. The native planner
// independently rereads the actual inventory and reconstructs every operation.
export function diskFingerprint(disk: DiskDevice): string {
  return JSON.stringify([disk.id, disk.size_bytes, disk.partition_style, disk.is_read_only, disk.is_offline, disk.is_clustered, disk.status, disk.readonly_reason,
    [...disk.partitions].sort((a, b) => a.offset_bytes - b.offset_bytes).map(p => [p.id, p.offset_bytes, p.size_bytes, p.volume_id, p.gpt_type, p.filesystem, p.drive_letter, p.label, p.is_data, p.is_boot, p.is_system, p.is_hidden, p.is_read_only, p.is_offline, p.health_status, p.encryption_status])]);
}

export function rebuildGaps(disk: DiskDevice): void {
  disk.partitions.sort((a, b) => a.offset_bytes - b.offset_bytes);
  let cursor = MiB;
  disk.unallocated_ranges = [];
  for (const p of disk.partitions) {
    if (p.offset_bytes > cursor) disk.unallocated_ranges.push({ offset_bytes: cursor, size_bytes: Math.floor(p.offset_bytes / MiB) * MiB - cursor });
    cursor = Math.max(cursor, Math.ceil((p.offset_bytes + p.size_bytes) / MiB) * MiB);
  }
  const end = Math.floor((disk.size_bytes - MiB) / MiB) * MiB;
  if (cursor < end) disk.unallocated_ranges.push({ offset_bytes: cursor, size_bytes: end - cursor });
  disk.unallocated_ranges = disk.unallocated_ranges.filter(gap => gap.size_bytes > 0);
  disk.largest_free_extent = Math.max(0, ...disk.unallocated_ranges.map(gap => gap.size_bytes));
}

function validLayout(disk: DiskDevice): void {
  if (!disk.id || !whole(disk.size_bytes) || disk.size_bytes < 34 * MiB || disk.partition_style !== 'GPT' || disk.partitions.length > 128) throw new Error('The draft requires a valid basic GPT disk.');
  const ids = new Set<string>(); let end = 0;
  for (const p of [...disk.partitions].sort((a, b) => a.offset_bytes - b.offset_bytes)) {
    if (!p.id || ids.has(p.id) || !whole(p.offset_bytes) || !whole(p.size_bytes) || !whole(p.offset_bytes + p.size_bytes) || p.size_bytes === 0 || p.offset_bytes < end || p.offset_bytes + p.size_bytes > disk.size_bytes - MiB) throw new Error('The draft has overlapping or invalid partition geometry.');
    ids.add(p.id); end = p.offset_bytes + p.size_bytes;
  }
}

export function draftPartitionReason(p: DiskPartition): string | null {
  const recovery = p.gpt_type?.toLowerCase() === recoveryType;
  if (!p.is_data && !recovery) return 'EFI, MSR and unsupported partition types are protected.';
  if (p.is_offline || p.is_read_only || p.filesystem !== 'NTFS' || !['unencrypted', 'FullyDecrypted'].includes(p.encryption_status) || p.health_status !== 'Healthy') return 'Draft changes require a healthy, writable, unencrypted NTFS volume.';
  return null;
}

export function projectDraft(draft: DiskDraft): { disk: DiskDevice; steps: DiskBatchStep[] } {
  if (draft.schema_version !== 1 || !Array.isArray(draft.edits) || draft.edits.length > MAX_EDITS) throw new Error('The saved draft format is invalid or too large.');
  const disk: DiskDevice = structuredClone(draft.baseline); validLayout(disk); rebuildGaps(disk);
  const steps: DiskBatchStep[] = [];
  function resize(id: string, offset: number, size: number) {
    const p = disk.partitions.find(item => item.id === id);
    if (!p) throw new Error('A partition in this draft no longer exists.');
    const reason = draftPartitionReason(p); if (reason) throw new Error(reason);
    if (!aligned(offset) || !aligned(size) || size < 32 * MiB || offset < MiB || !whole(offset + size) || offset + size > disk.size_bytes - MiB) throw new Error('Use an aligned size of at least 32 MiB inside this disk.');
    if (disk.partitions.some(other => other.id !== id && other.offset_bytes < offset + size && other.offset_bytes + other.size_bytes > offset)) throw new Error('Move the intervening partition before using this space.');
    if (offset === p.offset_bytes && size === p.size_bytes) throw new Error('This edit does not change the partition.');
    if (size < p.size_bytes && p.min_size_bytes != null && size < p.min_size_bytes) throw new Error('The proposed size is below the reported filesystem minimum.');
    const beforeOffset = p.offset_bytes, beforeSize = p.size_bytes;
    if (size < beforeSize) steps.push({ kind: 'shrink', partition_id: id, from_offset_bytes: beforeOffset, to_offset_bytes: beforeOffset, from_size_bytes: beforeSize, to_size_bytes: size, description: `Shrink ${partitionName(p)}` });
    if (offset !== beforeOffset) steps.push({ kind: 'move', partition_id: id, from_offset_bytes: beforeOffset, to_offset_bytes: offset, from_size_bytes: Math.min(beforeSize, size), to_size_bytes: Math.min(beforeSize, size), description: `Move ${partitionName(p)} ${offset < beforeOffset ? 'left' : 'right'}` });
    if (size > beforeSize) steps.push({ kind: 'grow', partition_id: id, from_offset_bytes: offset, to_offset_bytes: offset, from_size_bytes: beforeSize, to_size_bytes: size, description: `Extend ${partitionName(p)}` });
    p.offset_bytes = offset; p.size_bytes = size; p.free_bytes = null; rebuildGaps(disk);
  }
  for (const edit of draft.edits) {
    if (edit.kind === 'resize') resize(edit.partition_id, edit.offset_bytes, edit.size_bytes);
    else if (edit.kind === 'create') {
      if (!/^draft:[A-Za-z0-9-]{1,64}$/.test(edit.draft_id) || disk.partitions.some(p => p.id === edit.draft_id) || disk.partitions.length >= 128 || !aligned(edit.offset_bytes) || !aligned(edit.size_bytes) || edit.size_bytes < 32 * MiB || edit.filesystem !== 'NTFS' || typeof edit.label !== 'string' || edit.label.length > 32 || /[\x00-\x1f\\/:*?"<>|]/.test(edit.label) || edit.drive_letter !== null && !/^[D-Z]$/.test(edit.drive_letter)) throw new Error('The proposed new partition has invalid settings.');
      if (edit.drive_letter && disk.partitions.some(p => p.drive_letter === edit.drive_letter)) throw new Error('That drive letter is already used.');
      if (!disk.unallocated_ranges.some(gap => edit.offset_bytes >= gap.offset_bytes && edit.offset_bytes + edit.size_bytes <= gap.offset_bytes + gap.size_bytes)) throw new Error('The proposed new partition does not fit in unallocated space.');
      disk.partitions.push({ id: edit.draft_id, number: Math.max(0, ...disk.partitions.map(p => p.number)) + 1, offset_bytes: edit.offset_bytes, size_bytes: edit.size_bytes, label: edit.label, drive_letter: edit.drive_letter, filesystem: 'NTFS', volume_id: null, free_bytes: null, gpt_type: 'ebd0a0a2-b9e5-4433-87c0-68b6b72699c7', mbr_type: 0, is_boot: false, is_system: false, is_hidden: false, is_read_only: false, is_offline: false, is_active: false, health_status: 'Healthy', encryption_status: 'unencrypted', is_data: true, min_size_bytes: 32 * MiB, max_size_bytes: null, readonly_reason: null });
      steps.push({ kind: 'create', partition_id: edit.draft_id, from_offset_bytes: edit.offset_bytes, to_offset_bytes: edit.offset_bytes, from_size_bytes: 0, to_size_bytes: edit.size_bytes, description: `Create ${edit.label || 'NTFS partition'}${edit.drive_letter ? ` (${edit.drive_letter}:)` : ''}` });
      rebuildGaps(disk);
    } else if (edit.kind === 'extend_into') {
      const p = disk.partitions.find(item => item.id === edit.partition_id);
      const route = p ? spaceRoute(disk, p, edit.gap_offset_bytes) : null;
      if (!p || !route) throw new Error('This gap cannot be routed to the selected partition in the current draft.');
      for (const move of route.steps) resize(move.partitionId, move.to, move.size);
      resize(p.id, route.side === 'left' ? p.offset_bytes - route.gapSize : p.offset_bytes, p.size_bytes + route.gapSize);
    } else throw new Error('This draft contains an unsupported operation.');
    validLayout(disk);
  }
  return { disk, steps };
}

export function appendEdit(draft: DiskDraft | null, disk: DiskDevice, edit: DiskBatchEdit): DiskDraft {
  const next: DiskDraft = { schema_version: 1, baseline: draft?.baseline ?? structuredClone(disk), edits: [...(draft?.edits ?? []), edit] };
  projectDraft(next); return next;
}

export function readDiskDraft(raw: string | null): DiskDraft | null {
  if (!raw) return null;
  if (raw.length > MAX_BYTES) throw new Error('The saved disk draft is too large. Discard it to start again.');
  try { const draft = JSON.parse(raw) as DiskDraft; projectDraft(draft); return draft.edits.length ? draft : null; }
  catch { throw new Error('The saved disk draft is invalid. Discard it to start again.'); }
}
