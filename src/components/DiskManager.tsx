import { useCallback, useEffect, useRef, useState } from 'react';
import { HardDrive, RefreshCw, ShieldCheck } from 'lucide-react';
import { command, demo, errorMessage } from '../bridge';
import { bytes } from '../format';
import DiskResizeGuide from './DiskResizeGuide';
import DiskPartitionDialog from './DiskPartitionDialog';
import DiskBatchPlanner from './DiskBatchPlanner';
import type { DiskApplyResult, DiskDevice, DiskInventory, DiskPartition, DiskPlan, DiskRequest } from '../types';
const MiB = 1024 * 1024;
const operations = [['resize', 'Resize partition'], ['create', 'Create partition'], ['drive_letter', 'Change drive letter'], ['rename', 'Rename volume'], ['format', 'Format partition'], ['delete', 'Delete partition'], ['optimize', 'Optimize drive'], ['check_filesystem', 'Check filesystem']] as const;
function partitionName(partition: DiskPartition) { return `${partition.drive_letter ? `${partition.drive_letter}: ` : ''}${partition.label || `Partition ${partition.number}`}`; }
export default function DiskManager({ onBusyChange }: { onBusyChange: (busy: boolean) => void }) {
  const [inventory, setInventory] = useState<DiskInventory | null>(null); const [loading, setLoading] = useState(true); const [applying, setApplying] = useState(false);
  const [error, setError] = useState<string | null>(null); const [message, setMessage] = useState<string | null>(null);
  const [operationWarnings, setOperationWarnings] = useState<string[]>([]);
  const [revision, setRevision] = useState(0);
  const [openingWindowsTools, setOpeningWindowsTools] = useState(false);
  const [toolsRevision, setToolsRevision] = useState(0);
  const [diskId, setDiskId] = useState(''); const [partitionId, setPartitionId] = useState(''); const [operation, setOperation] = useState<DiskRequest['operation']>('resize');
  const [size, setSize] = useState(''); const [extentIndex, setExtentIndex] = useState('0'); const [letter, setLetter] = useState(''); const [filesystem, setFilesystem] = useState<'NTFS' | 'exFAT'>('NTFS'); const [label, setLabel] = useState('');
  const [plan, setPlan] = useState<DiskPlan | null>(null); const [confirmation, setConfirmation] = useState(''); const [now, setNow] = useState(Date.now());
  const [editor, setEditor] = useState<{ kind: 'partition'; id: string } | { kind: 'space'; offset: number } | null>(null);
  const [queuedRequest, setQueuedRequest] = useState<DiskRequest | null>(null);
  const reviewHeading = useRef<HTMLHeadingElement>(null);
  useEffect(() => { if (plan) { reviewHeading.current?.focus(); reviewHeading.current?.scrollIntoView({ block: 'nearest' }); } }, [plan]);
  useEffect(() => { onBusyChange(applying); }, [applying, onBusyChange]);
  const refresh = useCallback(async () => {
    setLoading(true); setError(null); setPlan(null); setEditor(null); setOperationWarnings([]); setRevision(value => value + 1);
    try { setInventory(await command<DiskInventory>('get_disk_inventory')); }
    catch (e) { setError(errorMessage(e)); } finally { setLoading(false); }
  }, []);
  useEffect(() => { void refresh(); }, [refresh]);
  const disk = inventory?.disks.find(value => value.id === diskId) ?? inventory?.disks[0];
  const partition = disk?.partitions.find(value => value.id === partitionId) ?? disk?.partitions.find(value => value.is_data) ?? disk?.partitions[0];
  const extent = disk?.unallocated_ranges[Number(extentIndex)];
  useEffect(() => { setPartitionId(''); setExtentIndex('0'); }, [disk?.id]);
  useEffect(() => { setSize(partition ? String(Math.floor(partition.size_bytes / MiB)) : ''); setLetter(partition?.drive_letter ?? ''); setLabel(partition?.label ?? ''); }, [partition]);
  useEffect(() => { if (operation === 'create') { setSize(extent ? String(Math.floor(extent.size_bytes / MiB)) : ''); setLetter(''); setLabel(''); } }, [operation, extent]);
  useEffect(() => { setPlan(null); setConfirmation(''); }, [disk?.id, partition?.id, operation, size, extentIndex, letter, filesystem, label]);
  useEffect(() => { if (!plan) return; const timer = setInterval(() => setNow(Date.now()), 1000); return () => clearInterval(timer); }, [plan]);
  const busy = loading || applying || openingWindowsTools; const canWrite = !!inventory?.supported && !!inventory.elevated && !demo;
  const numericSize = Number(size); const sizeValid = size.trim() !== '' && Number.isFinite(numericSize) && numericSize > 0 && Number.isSafeInteger(Math.round(numericSize * MiB));
  const canReview = !!disk && canWrite && !disk.readonly_reason && (operation === 'create' ? !!extent && sizeValid : !!partition && !partition.readonly_reason && (operation !== 'resize' || sizeValid));
  const destructive = operation === 'delete' || operation === 'format';
  async function openWindowsTools() {
    if (busy || !canWrite) return;
    setOpeningWindowsTools(true); setError(null); setMessage(null);
    try {
      await command<void>('open_windows_disk_management');
      setPlan(null); setConfirmation(''); setEditor(null); setQueuedRequest(null);
      setToolsRevision(value => value + 1);
      setMessage('Windows Disk Management was launched. Refresh disks in SysCtrl after making changes there.');
    } catch (e) { setError(errorMessage(e)); }
    finally { setOpeningWindowsTools(false); }
  }
  async function review(proposal?: DiskRequest) {
    if (!disk || !canReview) return;
    setLoading(true); setError(null); setMessage(null); setOperationWarnings([]); setPlan(null); setConfirmation('');
    const request: DiskRequest = { disk_id: disk.id, partition_id: operation === 'create' ? null : partition?.id ?? null, operation,
      size_bytes: operation === 'resize' || operation === 'create' ? Math.round(numericSize * MiB) : null,
      offset_bytes: operation === 'create' ? extent?.offset_bytes ?? null : null,
      drive_letter: operation === 'drive_letter' || operation === 'create' && letter ? letter.toUpperCase() : null,
      filesystem: operation === 'format' || operation === 'create' ? filesystem : null,
      label: operation === 'format' || operation === 'create' || operation === 'rename' ? label : null };
    try { setPlan(await command<DiskPlan>('preview_disk_operation', { request: proposal ?? request })); setNow(Date.now()); }
    catch (e) { setError(errorMessage(e)); } finally { setLoading(false); }
  }
  function reviewFromEditor(request: DiskRequest) {
    setEditor(null); setOperation(request.operation); setPartitionId(request.partition_id ?? '');
    setSize(String((request.size_bytes ?? 0) / MiB)); setLetter(request.drive_letter ?? '');
    setFilesystem(request.filesystem ?? 'NTFS'); setLabel(request.label ?? '');
    if (request.operation === 'create') setExtentIndex(String(disk?.unallocated_ranges.findIndex(gap => gap.offset_bytes === request.offset_bytes) ?? 0));
    setQueuedRequest(request);
  }
  // Wait for form invalidation effects before requesting an immutable review.
  useEffect(() => { if (queuedRequest) { setQueuedRequest(null); void review(queuedRequest); } }, [queuedRequest]);
  async function apply() {
    if (!plan || confirmation !== plan.confirmation_text || now >= plan.expires_at_ms || applying) return;
    setApplying(true); setError(null); setMessage(null); setOperationWarnings([]);
    try { const result = await command<DiskApplyResult>('apply_disk_operation', { planId: plan.plan_id, confirmation }); setInventory(result.inventory); setRevision(value => value + 1); setMessage(result.message); setOperationWarnings(result.warnings ?? []); }
    catch (e) { await refresh(); setError(`${errorMessage(e)} Refresh the disk map before trying another operation. A Windows operation may have already changed the disk.`); }
    finally { setPlan(null); setConfirmation(''); setApplying(false); }
  }
  return <>
    {inventory && inventory.disks.length > 0 && <DiskBatchPlanner key={toolsRevision} inventory={inventory} />}
    <section className="panel"><div className="panel-heading"><h2><HardDrive size={18} />Disk management</h2><button className="button secondary" disabled={busy} onClick={() => void refresh()}><RefreshCw size={15} />{loading ? 'Reading disks...' : 'Refresh disks'}</button></div><p className="muted">A physical view of your drives. Review one change at a time before applying it.</p><p className="panel-note">Windows · Basic GPT / MBR disks · Protected system partitions</p></section>
    {inventory?.notice && <div className="notice" role="status">{inventory.notice}</div>}
    <section className="panel"><h3>Windows disk tools</h3><p id="windows-disk-tools-description" className="muted">Open Windows’ built-in console to create partitions, shrink from the right edge, or extend into free space immediately on the right. SysCtrl’s advanced partition moves are not available for public use yet.</p><button className="button secondary" disabled={busy || !canWrite} aria-describedby="windows-disk-tools-description" onClick={() => void openWindowsTools()}>{openingWindowsTools ? 'Opening Windows Disk Management…' : 'Open Windows Disk Management'}</button>{!canWrite && <p className="panel-note">{demo ? 'Available in the Windows desktop app.' : inventory?.supported ? 'Administrator permission is required.' : 'Available on Windows.'}</p>}</section>
    {error && <div className="notice warning" role="alert">{error}</div>}
    {message && <div className="notice" role="status">{message}</div>}
    {operationWarnings.length > 0 && <div className="notice warning" role="alert"><strong>Windows reported warnings</strong><ul>{operationWarnings.map((warning, index) => <li key={index}>{warning}</li>)}</ul></div>}
    {applying && <div className="notice warning" role="status">Windows is applying your change. Keep SysCtrl open. This operation cannot be cancelled here; wait for the result.</div>}
    {loading && !inventory && <div className="panel empty-state" role="status">Reading physical disks...</div>}
    {inventory?.supported && !inventory.elevated && !demo && <div className="notice warning">Reopen SysCtrl as administrator to manage partitions.</div>}
    {inventory && !inventory.disks.length && <div className="panel empty-state">{inventory.supported ? 'No physical disks were reported by Windows.' : 'Partition changes are currently available on Windows only.'}</div>}
    {!!inventory?.disks.length && <section className="panel"><label className="inline-select">Physical drive<select aria-label="Physical drive" disabled={busy} value={disk?.id ?? ''} onChange={e => setDiskId(e.target.value)}>{inventory.disks.map(value => <option key={value.id} value={value.id}>Disk {value.number} · {value.name} · {bytes(value.size_bytes)}</option>)}</select></label>{disk && <><dl className="details"><div><dt>Layout</dt><dd>{disk.partition_style} · {disk.bus_type}</dd></div><div><dt>Status</dt><dd>{disk.status}</dd></div></dl><DiskMap disk={disk} selectedId={operation === 'create' ? null : partition?.id ?? null} disabled={busy} onPartition={id => { setPartitionId(id); setOperation('resize'); setPlan(null); setEditor({ kind: 'partition', id }); }} onExtent={index => { setExtentIndex(String(index)); setOperation('create'); setPlan(null); setEditor({ kind: 'space', offset: disk.unallocated_ranges[index].offset_bytes }); }} /><div className="disk-table"><table><thead><tr><th>Partition</th><th>Size</th><th>Free inside volume</th><th>Filesystem</th><th>Protection</th></tr></thead><tbody>{disk.partitions.map(part => <tr key={part.id}><td>{partitionName(part)}</td><td>{bytes(part.size_bytes)}</td><td>{part.free_bytes == null ? '—' : bytes(part.free_bytes)}</td><td>{part.filesystem || '—'}</td><td>{part.readonly_reason || (part.is_boot || part.is_system ? 'Windows volume · eligible resize and maintenance' : part.is_data ? 'Data partition' : 'Protected')}</td></tr>)}</tbody></table></div>{disk.readonly_reason && <p className="notice warning">{disk.readonly_reason}</p>}
    {partition && operation === 'resize' && <DiskResizeGuide key={`guide:${revision}:${disk.id}:${partition.id}`} diskId={disk.id} partition={partition} disabled={busy || !canWrite} onUseSize={value => { setSize(value); setPlan(null); setConfirmation(''); }} />}
    {disk.partitions.some(part => part.is_boot && part.id !== partition?.id) && <button className="button secondary" disabled={busy || !canWrite} onClick={() => { setPartitionId(disk.partitions.find(part => part.is_boot)!.id); setOperation('resize'); }}>Expand Windows volume</button>}
    <p className="panel-note">Click a partition to open its resize editor, or click unallocated space to create or extend a drive. Other drive tools are available below.</p><div className="disk-tools-form"><label>Operation<select aria-label="Disk operation" value={operation} disabled={busy || !canWrite || !!disk.readonly_reason} onChange={e => setOperation(e.target.value as DiskRequest['operation'])}>{operations.map(([value, name]) => <option key={value} value={value}>{name}</option>)}</select></label>
      {operation !== 'create' && <label>Partition<select aria-label="Target partition" disabled={busy || !canWrite} value={partition?.id ?? ''} onChange={e => setPartitionId(e.target.value)}>{disk.partitions.map(part => <option key={part.id} value={part.id}>{partitionName(part)} · {bytes(part.size_bytes)}</option>)}</select></label>}
      {operation === 'create' && <label>Unallocated space<select aria-label="Unallocated space" disabled={busy || !canWrite} value={extentIndex} onChange={e => setExtentIndex(e.target.value)}>{disk.unallocated_ranges.map((range, index) => <option key={range.offset_bytes} value={index}>{bytes(range.size_bytes)} available · offset {bytes(range.offset_bytes)}</option>)}</select></label>}
      {(operation === 'create' || operation === 'resize') && <label>New partition size (MiB)<input type="number" min={1} step="any" disabled={busy || !canWrite} value={size} onChange={e => setSize(e.target.value)} />{operation === 'resize' && partition && <span className="muted">{partition.min_size_bytes != null && partition.max_size_bytes != null ? `Windows-supported range: ${Math.ceil(partition.min_size_bytes / MiB).toLocaleString()}–${Math.floor(partition.max_size_bytes / MiB).toLocaleString()} MiB. 1,024 MiB = 1 GiB.` : 'Windows calculates the supported resize range when you review this change.'}</span>}</label>}
      {(operation === 'drive_letter' || operation === 'create') && <label>{operation === 'create' ? 'Drive letter (optional)' : 'New drive letter'}<select aria-label="New drive letter" value={letter} disabled={busy || !canWrite} onChange={e => setLetter(e.target.value)}><option value="">{operation === 'create' ? 'No drive letter' : 'Choose a letter'}</option>{'DEFGHIJKLMNOPQRSTUVWXYZ'.split('').map(value => <option key={value} value={value}>{value}:</option>)}</select>{operation === 'create' && !letter && <span className="muted">Choose a free letter to show the new volume in File Explorer.</span>}</label>}
      {(operation === 'create' || operation === 'format') && <><label>Filesystem<select aria-label="Filesystem" disabled={busy || !canWrite} value={filesystem} onChange={e => setFilesystem(e.target.value as 'NTFS' | 'exFAT')}><option value="NTFS">NTFS</option><option value="exFAT">exFAT</option></select></label><label>Volume label<input disabled={busy || !canWrite} maxLength={32} value={label} onChange={e => setLabel(e.target.value)} /></label></>}
    </div>
    {operation === 'rename' && <label className="disk-confirm-label">New volume label<input aria-label="New volume label" disabled={busy || !canWrite} maxLength={partition?.filesystem === 'exFAT' ? 15 : 32} value={label} onChange={e => setLabel(e.target.value)} /><span className="muted">Changes the name in File Explorer. Files and partition size stay unchanged.</span></label>}
    {operation === 'optimize' && <p className="panel-note">Windows chooses the maintenance supported by your drive, including TRIM for supported SSDs. Some drives need no action. This does not resize partitions.</p>}
    {operation === 'check_filesystem' && <p className="panel-note">Scan NTFS for errors while the drive stays online. No automatic repair or reboot. Windows may record detected errors in filesystem metadata.</p>}
    {destructive && <p className="notice warning">{operation === 'format' ? 'Formatting erases the selected volume’s files.' : 'Deleting removes the selected partition and its files.'} Keep a verified backup before proceeding. Windows system and boot volumes are blocked.</p>}
    <button className="button secondary" disabled={busy || !canReview} onClick={() => void review()}>{loading ? 'Preparing review...' : 'Review change'}</button>
    {plan && <section className="disk-review" aria-labelledby="disk-review-title"><h3 id="disk-review-title" ref={reviewHeading} tabIndex={-1}>Review your change</h3><p>{plan.summary}</p><ul className="operation-steps">{plan.warnings.map(warning => <li key={warning}>{warning}</li>)}</ul><label className="disk-confirm-label">Type <strong>{plan.confirmation_text}</strong> to confirm<input aria-label="Disk change confirmation" autoComplete="off" spellCheck={false} value={confirmation} disabled={applying} onChange={e => setConfirmation(e.target.value)} /></label><p role="status">{now >= plan.expires_at_ms ? 'This review expired. Refresh the disk map and review again.' : 'This review expires after two minutes. SysCtrl re-checks the disk before applying.'}</p><div className="disk-operation-actions"><button className="button secondary" disabled={applying} onClick={() => setPlan(null)}>Cancel review</button><button className="button primary" disabled={applying || confirmation !== plan.confirmation_text || now >= plan.expires_at_ms} onClick={() => void apply()}>{applying ? 'Applying...' : 'Apply disk change'}</button></div></section>}
    {editor && <DiskPartitionDialog key={`editor:${revision}:${disk.id}:${editor.kind === 'partition' ? editor.id : editor.offset}`} disk={disk} selection={editor} usedLetters={inventory.disks.flatMap(value => value.partitions.flatMap(part => part.drive_letter ? [part.drive_letter] : []))} canWrite={canWrite && !busy} onClose={() => setEditor(null)} onReview={reviewFromEditor} />}
    </> }</section>}
    <details className="panel disclosure"><summary><ShieldCheck size={18} /><span>Supported operations & limits</span></summary><div className="disclosure-content"><p>Resize eligible NTFS partitions, create and format data partitions as NTFS or exFAT, rename volumes without formatting, change data drive letters, or delete eligible data partitions. Optimize supported NTFS volumes using Windows maintenance, or scan them for filesystem errors without an automatic repair. Creating a partition also formats it.</p><p>Encrypted or unknown-encryption volumes, EFI, recovery, reserved, dynamic, clustered, offline, read-only, and Storage Spaces disks are protected. The running Windows volume supports eligible NTFS resizing and maintenance. EFI and other reserved boot partitions stay protected.</p><p>SysCtrl does not move partitions, clone disks, recover deleted files, convert partition tables, manage RAID, or run offline boot operations. These features need separate implementations and validation.</p></div></details>
  </>;
}
function DiskMap({ disk, selectedId, disabled, onPartition, onExtent }: { disk: DiskDevice; selectedId: string | null; disabled: boolean; onPartition: (id: string) => void; onExtent: (index: number) => void }) {
  const segments = [...disk.partitions.map(part => ({ id: part.id, index: -1, offset: part.offset_bytes, size: part.size_bytes, label: partitionName(part), protected: !part.is_data, free: false })), ...disk.unallocated_ranges.map((range, index) => ({ id: '', index, offset: range.offset_bytes, size: range.size_bytes, label: 'Unallocated', protected: false, free: true }))].sort((a, b) => a.offset - b.offset);
  return <div className="disk-map" role="group" aria-label={`Disk ${disk.number} partition map`}>{segments.map(part => <button type="button" key={`${part.offset}-${part.label}`} className={`disk-segment ${part.free ? 'free' : ''} ${part.protected ? 'protected' : ''}`} style={{ flexGrow: part.size / disk.size_bytes * 100, flexBasis: 0 }} title={`${part.label} · ${bytes(part.size)}`} aria-label={`${part.label}, ${bytes(part.size)}`} aria-pressed={!part.free && part.id === selectedId} disabled={disabled} onClick={() => part.free ? onExtent(part.index) : onPartition(part.id)}><strong>{part.label}</strong><span>{bytes(part.size)}</span></button>)}</div>;
}
