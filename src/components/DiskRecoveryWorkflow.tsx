import { useEffect, useState } from 'react';
import { command, errorMessage } from '../bridge';
import { bytes } from '../format';
import type { DiskBatchPlan, DiskInventory, DiskRecoveryJob } from '../types';

const activeStates = new Set(['preparing', 'scheduled', 'running', 'interrupted', 'failed', 'awaiting_windows_verification']);
export default function DiskRecoveryWorkflow({ inventory, plan, onPrepared, onLocked }: {
  inventory: DiskInventory; plan: DiskBatchPlan | null; onPrepared: (plan: DiskBatchPlan) => void; onLocked: (locked: boolean) => void;
}) {
  const [job, setJob] = useState<DiskRecoveryJob | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [storage, setStorage] = useState('');
  const [baseDirectory, setBaseDirectory] = useState('');
  const [workerPath, setWorkerPath] = useState('');
  const [backupAcknowledged, setBackupAcknowledged] = useState(false);
  const [confirmation, setConfirmation] = useState('');
  const [now, setNow] = useState(Date.now);
  const reviewIdentity = plan ? `${plan.plan_id}:${plan.expires_at_ms}` : null;
  const [previousReview, setPreviousReview] = useState(reviewIdentity);
  if (previousReview !== reviewIdentity) {
    // Reset before committing the new review's controls. A passive effect can
    // expose the preparation acknowledgement as checked, then erase a click.
    // Keep durable job status mounted while invalidating only user approval.
    setPreviousReview(reviewIdentity); setConfirmation(''); setBackupAcknowledged(false);
  }
  const executing = !!job && activeStates.has(job.state);
  const locked = busy || executing || job?.state === 'prepared';
  useEffect(() => { onLocked(locked); }, [locked, onLocked]);
  useEffect(() => {
    let active = true;
    void command<DiskRecoveryJob>('get_disk_recovery_status').then(result => { if (active) setJob(result); }).catch(e => { if (active) setError(errorMessage(e)); });
    return () => { active = false; };
  }, []);
  useEffect(() => {
    if (!executing) return;
    let active = true;
    let inFlight = false;
    const timer = setInterval(() => {
      if (inFlight) return;
      inFlight = true;
      void command<DiskRecoveryJob>('get_disk_recovery_status').then(result => { if (active) setJob(result); }).catch(e => { if (active) setError(errorMessage(e)); }).finally(() => { inFlight = false; });
    }, 5000);
    return () => { active = false; clearInterval(timer); };
  }, [executing]);
  useEffect(() => {
    if (!plan?.expires_at_ms) return;
    setNow(Date.now());
    const timer = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(timer);
  }, [plan?.plan_id, plan?.expires_at_ms]);
  const expired = !!plan?.expires_at_ms && plan.expires_at_ms <= now;
  const vmReview = plan?.recovery_readiness?.execution_scope === 'qemu_validation';
  async function prepare() {
    if (!plan?.plan_id || !storage) return;
    setBusy(true); setError(null);
    try {
      const selected = JSON.parse(storage) as { disk: string; partition: string };
      const result = await command<DiskRecoveryJob>('prepare_disk_recovery', { planId: plan.plan_id, storageDiskId: selected.disk, storagePartitionId: selected.partition, baseDirectory, workerPath, acknowledgeBackupWarning: backupAcknowledged });
      setJob(result);
      if (result.reviewed_plan) onPrepared(result.reviewed_plan);
    } catch (e) {
      setError(errorMessage(e));
      // Preparation can fail after it has durably reserved a job. Surface that
      // state so the user can cancel it without restarting the application.
      try { setJob(await command<DiskRecoveryJob>('get_disk_recovery_status')); } catch { /* Preserve the preparation failure. */ }
    }
    finally { setBusy(false); }
  }
  async function apply() {
    if (!plan?.plan_id) return;
    setBusy(true); setError(null);
    try { setJob(await command<DiskRecoveryJob>('schedule_disk_batch', { planId: plan.plan_id, confirmation, acknowledgeBackupWarning: backupAcknowledged })); }
    catch (e) {
      setError(errorMessage(e));
      try { setJob(await command<DiskRecoveryJob>('get_disk_recovery_status')); } catch { /* Preserve the original actionable failure. */ }
    }
    finally { setBusy(false); }
  }
  async function cancel() {
    setBusy(true); setError(null);
    try { setJob(await command<DiskRecoveryJob>('cancel_disk_recovery')); }
    catch (e) { setError(errorMessage(e)); }
    finally { setBusy(false); }
  }
  return <div role="group" aria-label="Recovery execution">
    {error && <p className="notice warning" role="alert">{error}</p>}
    {job && job.state !== 'unavailable' && <div className="disk-review" role="status">
      <h3>Recovery job: {job.state.replaceAll('_', ' ')}</h3>
      <p>{job.operation_index} of {job.operation_count} operations verified.</p>
      {job.error && <p className="notice warning">{job.error}</p>}
      {job.results.length > 0 && <ol>{job.results.map(result => <li key={result.index}>{result.message} {result.verified ? 'Verified.' : 'Unverified.'}</li>)}</ol>}
      {job.state === 'completed' && <p>Windows started and the final partition layout and NTFS sizes matched the approved job.</p>}
      {!job.writes_started && !['completed', 'cancelled'].includes(job.state) && <button className="button secondary" disabled={busy} onClick={() => void cancel()}>Cancel recovery job before execution</button>}
      {job.writes_started && job.state !== 'completed' && <p>Writes have begun. Keep recovery open if it stops. Cancellation and whole-batch rollback are unavailable here.</p>}
    </div>}
    {plan && <>
      {plan.filesystem_limits?.length > 0 && <ul aria-label="Current filesystem limits">{plan.filesystem_limits.map(limit => <li key={limit.partition_guid}>NTFS minimum: {bytes(limit.minimum)}; currently reported maximum: {bytes(limit.maximum)}. Limits are checked again before execution.</li>)}</ul>}
      {expired && <p className="notice warning">This review expired. Refresh and review the disk again before scheduling.</p>}
      {vmReview && !executing && job?.state !== 'prepared' && <fieldset disabled={busy || expired}>
        <legend>Disposable VM recovery preparation</legend>
        <p>These development controls work only in the QEMU test VM. Select untouched storage on a separate internal virtual disk or optional USB.</p>
        <label>Recovery storage<select aria-label="Recovery storage" value={storage} onChange={e => setStorage(e.target.value)}><option value="">Choose an untouched NTFS volume</option>{inventory.disks.filter(d => d.id !== plan.projected.id).flatMap(d => d.partitions.filter(p => p.filesystem === 'NTFS' && p.health_status === 'Healthy' && p.encryption_status === 'unencrypted').map(p => <option key={p.id} value={JSON.stringify({ disk: d.id, partition: p.id })}>Disk {d.number} · {p.drive_letter ? `${p.drive_letter}:` : p.label || 'NTFS volume'} · {bytes(p.free_bytes)} free</option>))}</select></label>
        <label>Verified WinPE base folder<input value={baseDirectory} onChange={e => setBaseDirectory(e.target.value)} /></label>
        <label>Native recovery worker path<input value={workerPath} onChange={e => setWorkerPath(e.target.value)} /></label>
      </fieldset>}
      <label><input type="checkbox" checked={backupAcknowledged} disabled={busy || executing} onChange={e => setBackupAcknowledged(e.target.checked)} /> I understand that interruption or failure can cause data loss. A backup is recommended; I choose whether to proceed without one.</label>
      {vmReview && job?.state !== 'prepared' && !executing && <button className="button secondary" disabled={busy || expired || !plan.plan_id || !storage || !baseDirectory || !workerPath || !backupAcknowledged} onClick={() => void prepare()}>{busy ? 'Preparing recovery…' : 'Prepare recovery environment'}</button>}
      {job?.state === 'prepared' && job.can_schedule && plan.can_schedule && <label>Type {plan.confirmation_text} to confirm this exact batch<input autoComplete="off" value={confirmation} disabled={busy} onChange={e => setConfirmation(e.target.value)} /></label>}
      <button className="button primary" disabled={busy || executing || expired || !plan.can_schedule || !job?.can_schedule || !backupAcknowledged || confirmation !== plan.confirmation_text} onClick={() => void apply()}>Apply and restart</button>
    </>}
  </div>;
}
