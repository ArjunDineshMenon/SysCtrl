import { useEffect, useState } from 'react';
import { command, errorMessage } from '../bridge';
import { bytes } from '../format';
import { partitionName } from '../diskLayout';
import DiskPartitionDialog from './DiskPartitionDialog';
import DiskRecoveryWorkflow from './DiskRecoveryWorkflow';
import type { DiskBatchEdit, DiskBatchPlan, DiskDraft, DiskInventory, DiskRequest } from '../types';
const KEY = 'sysctrl.disk-draft.v1';
function restoreDraft(): DiskDraft | null {
  try {
    const text = localStorage.getItem(KEY);
    if (!text || text.length > 256_000) return null;
    const value = JSON.parse(text) as DiskDraft;
    return value?.schema_version === 1 && typeof value.baseline?.id === 'string' && Array.isArray(value.baseline.partitions) && Array.isArray(value.edits) && value.edits.length <= 64 ? value : null;
  } catch { return null; }
}
export default function DiskBatchPlanner({ inventory }: { inventory: DiskInventory }) {
  const [draft, setDraft] = useState<DiskDraft | null>(restoreDraft);
  const [diskId, setDiskId] = useState(draft?.baseline.id ?? inventory.disks[0]?.id ?? '');
  const [plan, setPlan] = useState<DiskBatchPlan | null>(null);
  const [busy, setBusy] = useState(false);
  const [recoveryLocked, setRecoveryLocked] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [storageError, setStorageError] = useState<string | null>(null);
  const [review, setReview] = useState(false);
  const [editor, setEditor] = useState<{ kind: 'partition'; id: string } | { kind: 'space'; offset: number } | null>(null);
  const actual = inventory.disks.find(d => d.id === diskId);
  useEffect(() => {
    try { if (draft) localStorage.setItem(KEY, JSON.stringify(draft)); else localStorage.removeItem(KEY); setStorageError(null); }
    catch { setStorageError('This draft could not be saved. Keep the app open to retain pending edits.'); }
  }, [draft]);
  useEffect(() => {
    let active = true;
    setPlan(null); setError(null); setReview(false); setEditor(null);
    if (!draft?.edits.length) { setBusy(false); return; }
    setBusy(true);
    void command<DiskBatchPlan>('preview_disk_batch', { draft }).then(result => { if (active) setPlan(result); }).catch(e => { if (active) setError(errorMessage(e)); }).finally(() => { if (active) setBusy(false); });
    return () => { active = false; };
  }, [draft, inventory]);
  const projected = plan?.projected ?? actual;
  function append(edit: DiskBatchEdit) {
    if (!actual || busy || recoveryLocked) return;
    setDraft(previous => ({ schema_version: 1, baseline: previous?.baseline ?? actual, edits: [...(previous?.edits ?? []), edit] }));
    setEditor(null);
  }
  function queue(request: DiskRequest) {
    if (request.operation === 'create') {
      if (request.filesystem !== 'NTFS') { setError('Pending batches currently support NTFS creation only.'); setEditor(null); return; }
      append({ kind: 'create', draft_id: `draft:${crypto.randomUUID()}`, offset_bytes: request.offset_bytes!, size_bytes: request.size_bytes!, label: request.label ?? '', drive_letter: request.drive_letter, filesystem: 'NTFS' });
    } else if (request.partition_id) {
      append({ kind: 'resize', partition_id: request.partition_id, offset_bytes: request.offset_bytes ?? projected!.partitions.find(p => p.id === request.partition_id)!.offset_bytes, size_bytes: request.size_bytes! });
    }
  }
  const count = draft?.edits.length ?? 0;
  return <section className="panel" aria-label="Pending partition changes">
    <div className="panel-heading"><h2>Plan partition changes</h2><span>{count} pending</span></div>
    <p className="muted">Edit the proposed layout, then review the complete batch. Drafts never change your disks.</p>
    <p className="notice warning">The native recovery executor is under disposable-VM validation. Physical disk batches remain unavailable until boot, interruption and hardware testing pass.</p>
    {storageError && <p role="alert">{storageError}</p>}{error && <p className="notice warning" role="alert">{error} Undo the last edit or discard this draft to continue.</p>}
    <label>Planning drive<select aria-label="Planning drive" value={diskId} disabled={busy || recoveryLocked || count > 0} onChange={e => { setDiskId(e.target.value); setDraft(null); }}>{inventory.disks.map(d => <option key={d.id} value={d.id}>Disk {d.number} - {d.name}</option>)}</select></label>
    {!actual && <p role="alert">The saved draft's disk is not present. No operation can run.</p>}
    {projected && <div className="disk-map" role="group" aria-label="Proposed disk layout">
      {[...projected.partitions.map(p => ({ offset: p.offset_bytes, size: p.size_bytes, name: partitionName(p), id: p.id })), ...projected.unallocated_ranges.map(g => ({ offset: g.offset_bytes, size: g.size_bytes, name: 'Unallocated', id: null }))].sort((a, b) => a.offset - b.offset).map(segment => <button key={`${segment.offset}:${segment.id}`} className={`disk-segment ${segment.id ? '' : 'free'}`} style={{ flexGrow: segment.size / projected.size_bytes * 100, flexBasis: 0 }} disabled={busy || recoveryLocked || !!error || !!projected.readonly_reason} onClick={() => setEditor(segment.id ? { kind: 'partition', id: segment.id } : { kind: 'space', offset: segment.offset })}><strong>{segment.name}</strong><span>{bytes(segment.size)}</span></button>)}
    </div>}
    {busy && <p role="status">Validating the pending layout...</p>}
    {count > 0 && <ol aria-label="Pending edits">{draft!.edits.map((edit, index) => <li key={index}>{edit.kind === 'create' ? `Create ${edit.label || 'new drive'} (${bytes(edit.size_bytes)})` : edit.kind === 'resize' ? `Resize / move partition to ${bytes(edit.size_bytes)}` : 'Extend into selected unallocated space'}</li>)}</ol>}
    <div className="disk-operation-actions"><button className="button secondary" disabled={busy || recoveryLocked || !count} onClick={() => setDraft(d => d ? { ...d, edits: d.edits.slice(0, -1) } : null)}>Undo last change</button><button className="button secondary" disabled={busy || recoveryLocked || !draft} onClick={() => { setDraft(null); setDiskId(inventory.disks[0]?.id ?? ''); }}>Discard all</button><button className="button primary" disabled={busy || !plan || !count || !!error} onClick={() => setReview(true)}>Review pending changes</button></div>
    {review && plan && <div className="disk-review"><h3>Review partition batch</h3><ol>{plan.steps.map((step, i) => <li key={i}>{step.description}</li>)}</ol><p>Keep a backup and connect to power. Safe recovery and scratch storage must survive every operation in the batch.</p>{plan.blockers.map(reason => <p className="notice warning" key={reason}>{reason}</p>)}</div>}
    <DiskRecoveryWorkflow inventory={inventory} plan={review ? plan : null} onPrepared={setPlan} onLocked={setRecoveryLocked} />
    {editor && projected && <DiskPartitionDialog disk={projected} selection={editor} draftMode canWrite={!busy && !recoveryLocked && !error} usedLetters={inventory.disks.flatMap(d => (d.id === projected.id ? projected : d).partitions.flatMap(p => p.drive_letter ? [p.drive_letter] : []))} onClose={() => setEditor(null)} onReview={queue} onDraftExtend={(partition_id, gap_offset_bytes) => append({ kind: 'extend_into', partition_id, gap_offset_bytes })} />}
  </section>;
}
