import { useEffect, useRef, useState, type PointerEvent } from 'react';
import { ArrowLeftRight, X } from 'lucide-react';
import { command, errorMessage } from '../bridge';
import { bytes } from '../format';
import { MiB, onlineResizeRange, partitionName, resizeWindow, spaceRoute } from '../diskLayout';
import type { DiskDevice, DiskPartition, DiskRequest, DiskResizeAssessment } from '../types';

type Selection = { kind: 'partition'; id: string } | { kind: 'space'; offset: number };
interface Props { disk: DiskDevice; selection: Selection; canWrite: boolean; usedLetters: string[]; onClose: () => void; onReview: (request: DiskRequest) => void; draftMode?: boolean; onDraftExtend?: (partitionId: string, gapOffset: number) => void }

export default function DiskPartitionDialog({ disk, selection, canWrite, usedLetters, onClose, onReview, draftMode = false, onDraftExtend }: Props) {
  const dialog = useRef<HTMLDialogElement>(null);
  const closeButton = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    const previous = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    const element = dialog.current;
    element?.showModal(); closeButton.current?.focus();
    return () => { element?.close(); previous?.focus(); };
  }, []);
  const partition = selection.kind === 'partition' ? disk.partitions.find(p => p.id === selection.id) : null;
  const extent = selection.kind === 'space' ? disk.unallocated_ranges.find(gap => gap.offset_bytes === selection.offset) : null;
  return <dialog ref={dialog} className="partition-dialog" aria-labelledby="partition-dialog-title" onCancel={onClose} onKeyDown={e => {
    if (e.key !== 'Tab') return;
    const items = [...e.currentTarget.querySelectorAll<HTMLElement>('button:not(:disabled), input:not(:disabled), select:not(:disabled), [tabindex="0"]')].filter(el => el.getClientRects().length > 0);
    const first = items[0], last = items.at(-1);
    if (e.shiftKey && document.activeElement === first) { e.preventDefault(); last?.focus(); }
    else if (!e.shiftKey && document.activeElement === last) { e.preventDefault(); first?.focus(); }
  }}>
    <div className="panel-heading"><h2 id="partition-dialog-title">{partition ? `Resize / move ${partitionName(partition)}` : 'Use unallocated space'}</h2><button ref={closeButton} className="button secondary icon-button" aria-label="Close partition editor" onClick={onClose}><X size={18} /></button></div>
    <p className="muted">Disk {disk.number} · {disk.name}</p>
    {partition ? <ResizeEditor disk={disk} partition={partition} canWrite={canWrite} onReview={onReview} draftMode={draftMode} /> : extent ? <SpaceEditor disk={disk} extent={extent} usedLetters={usedLetters} canWrite={canWrite} onReview={onReview} onDraftExtend={onDraftExtend} /> : <p role="alert">This selection changed. Close the editor and refresh the disk map.</p>}
  </dialog>;
}

function ResizeEditor({ disk, partition: p, canWrite, onReview, draftMode }: { disk: DiskDevice; partition: DiskPartition; canWrite: boolean; onReview: Props['onReview']; draftMode: boolean }) {
  const [assessment, setAssessment] = useState<DiskResizeAssessment | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [checking, setChecking] = useState(false);
  const [start, setStart] = useState(p.offset_bytes);
  const [end, setEnd] = useState(p.offset_bytes + p.size_bytes);
  const [sizeInput, setSizeInput] = useState(String(Math.floor(p.size_bytes / MiB)));
  const [side, setSide] = useState<'left' | 'right'>('right');
  const track = useRef<HTMLDivElement>(null);
  const drag = useRef<{ mode: 'left' | 'right' | 'move'; x: number; start: number; end: number; width: number } | null>(null);
  useEffect(() => {
    let active = true;
    if (draftMode || !canWrite || disk.readonly_reason || p.readonly_reason) return;
    setChecking(true);
    void command<DiskResizeAssessment>('inspect_disk_resize', { diskId: disk.id, partitionId: p.id }).then(result => {
      if (!active) return;
      if (result.disk_id !== disk.id || result.partition_id !== p.id || result.current_size_bytes !== p.size_bytes) throw new Error('The disk changed. Close this editor and refresh the disk map.');
      setAssessment(result);
    }).catch(e => { if (active) setError(errorMessage(e)); }).finally(() => { if (active) setChecking(false); });
    return () => { active = false; };
  }, [canWrite, disk.id, disk.readonly_reason, p.id, p.size_bytes, p.readonly_reason, draftMode]);
  const window = resizeWindow(disk, p);
  const total = Math.max(1, window.end - window.start);
  const range = draftMode ? { min: Math.ceil(Math.max(32 * MiB, p.min_size_bytes ?? p.size_bytes - (p.free_bytes ?? 0)) / MiB), max: Math.floor((window.end - p.offset_bytes) / MiB) } : onlineResizeRange(p, assessment);
  const min = (range?.min ?? Math.floor(p.size_bytes / MiB)) * MiB;
  const maxEnd = range ? Math.min(window.end, p.offset_bytes + range.max * MiB) : end;
  const editable = canWrite && !!range && !disk.readonly_reason && !p.readonly_reason;
  const relocation = start !== p.offset_bytes;
  const changed = end - start !== p.size_bytes || relocation;
  const currentSize = end - start;
  const inputValid = /^\d+$/.test(sizeInput) && Number.isSafeInteger(Number(sizeInput) * MiB) && Number(sizeInput) * MiB === currentSize;
  function update(nextStart: number, nextEnd: number) {
    setStart(nextStart); setEnd(nextEnd); setSizeInput(String((nextEnd - nextStart) / MiB));
  }
  function sizeChange(value: string, edge = side) {
    setSizeInput(value);
    if (!/^\d+$/.test(value)) return;
    const size = Number(value) * MiB;
    const limit = edge === 'right' ? maxEnd - start : end - window.start;
    if (!editable || !Number.isSafeInteger(size) || size < min || size > limit) return;
    if (edge === 'right') { setEnd(start + size); } else { setStart(end - size); }
  }
  function begin(e: PointerEvent<HTMLButtonElement>, mode: 'left' | 'right' | 'move') {
    if (!editable || !track.current) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    if (mode !== 'move') setSide(mode);
    drag.current = { mode, x: e.clientX, start, end, width: track.current.getBoundingClientRect().width };
  }
  function move(e: PointerEvent<HTMLButtonElement>) {
    const initial = drag.current;
    if (!initial || initial.width <= 0) return;
    const delta = Math.round((e.clientX - initial.x) / initial.width * total / MiB) * MiB;
    if (initial.mode === 'right') update(initial.start, Math.max(initial.start + min, Math.min(maxEnd, initial.end + delta)));
    if (initial.mode === 'left') update(Math.max(window.start, Math.min(initial.end - min, initial.start + delta)), initial.end);
    if (initial.mode === 'move') {
      const bounded = Math.max(window.start - initial.start, Math.min(window.end - initial.end, delta));
      update(initial.start + bounded, initial.end + bounded);
    }
  }
  function keyboard(edge: 'left' | 'right', key: string, shift: boolean) {
    const step = (shift ? 1024 : 1) * MiB;
    if (edge === 'right') update(start, key === 'Home' ? start + min : key === 'End' ? maxEnd : Math.max(start + min, Math.min(maxEnd, end + (key === 'ArrowLeft' ? -step : step))));
    else update(key === 'Home' ? window.start : key === 'End' ? end - min : Math.max(window.start, Math.min(end - min, start + (key === 'ArrowLeft' ? -step : step))), end);
    setSide(edge);
  }
  const reason = disk.readonly_reason || p.readonly_reason || (!canWrite ? 'Administrator access is required to resize partitions.' : null) || assessment?.blocked_reason;
  const review = () => onReview({ disk_id: disk.id, partition_id: p.id, operation: 'resize', size_bytes: currentSize, offset_bytes: draftMode ? start : null, drive_letter: null, filesystem: null, label: null });
  return <>
    <p className="partition-help">Drag an edge to change the size. Drag the middle to preview a move into adjacent space. Arrow keys adjust an edge by 1 MiB; Shift adjusts by 1 GiB.</p>
    {checking && <p role="status">Checking Windows resize limits…</p>}
    {error && <p className="notice warning" role="alert">{error}</p>}
    {reason && <p className="notice warning">{reason}</p>}
    <div ref={track} className="partition-slider" aria-label="Proposed partition layout">
      <div className="partition-slider-free" style={{ width: `${(start - window.start) / total * 100}%` }} />
      <div className="partition-slider-volume" style={{ width: `${currentSize / total * 100}%` }}>
        {(['left', 'right'] as const).map(edge => <button key={edge} type="button" className={`partition-handle ${edge}`} role="slider" aria-label={`${edge === 'left' ? 'Left' : 'Right'} partition edge`} aria-valuemin={edge === 'left' ? window.start / MiB : (start + min) / MiB} aria-valuemax={edge === 'left' ? (end - min) / MiB : maxEnd / MiB} aria-valuenow={(edge === 'left' ? start : end) / MiB} aria-valuetext={`${bytes(currentSize)} partition; ${bytes(edge === 'left' ? start - window.start : window.end - end)} unallocated ${edge === 'left' ? 'before' : 'after'}`} disabled={!editable} onPointerDown={e => begin(e, edge)} onPointerMove={move} onPointerUp={() => { drag.current = null; }} onPointerCancel={() => { drag.current = null; }} onKeyDown={e => { if (['ArrowLeft', 'ArrowRight', 'Home', 'End'].includes(e.key) && editable) { e.preventDefault(); keyboard(edge, e.key, e.shiftKey); } }}><span aria-hidden="true">⋮</span></button>)}
        <button type="button" className="partition-body" aria-label="Preview moving partition" disabled={!editable} onPointerDown={e => begin(e, 'move')} onPointerMove={move} onPointerUp={() => { drag.current = null; }} onPointerCancel={() => { drag.current = null; }} onKeyDown={e => { if (editable && ['ArrowLeft', 'ArrowRight'].includes(e.key)) { e.preventDefault(); const delta = (e.key === 'ArrowLeft' ? -1 : 1) * (e.shiftKey ? 1024 : 1) * MiB; const bounded = Math.max(window.start - start, Math.min(window.end - end, delta)); update(start + bounded, end + bounded); } }}><strong>{partitionName(p)}</strong><span>{bytes(currentSize)}</span><ArrowLeftRight size={16} aria-hidden="true" /></button>
      </div>
      <div className="partition-slider-free" style={{ width: `${(window.end - end) / total * 100}%` }} />
    </div>
    <dl className="partition-space-details"><div><dt>Unallocated before</dt><dd>{bytes(start - window.start)}</dd></div><div><dt>Partition size</dt><dd>{bytes(currentSize)}</dd></div><div><dt>Unallocated after</dt><dd>{bytes(window.end - end)}</dd></div></dl>
    <div className="disk-tools-form"><label>Keep unallocated space on<select aria-label="Shrink side" value={side} disabled={!editable} onChange={e => { const next = e.target.value as typeof side; setSide(next); update(p.offset_bytes, p.offset_bytes + p.size_bytes); }}><option value="right">Right — Windows resize</option><option value="left">Left — recovery preview</option></select></label><label>Partition size (MiB)<input aria-label="Popup partition size (MiB)" type="number" step={1} min={range?.min} max={side === 'right' ? (maxEnd - start) / MiB : (end - window.start) / MiB} disabled={!editable} value={sizeInput} onChange={e => sizeChange(e.target.value)} /></label></div>
    {editable && <label className="partition-size-control">Partition size slider<input aria-label="Partition size slider" type="range" min={range.min} max={side === 'right' ? (maxEnd - start) / MiB : (end - window.start) / MiB} step={1} value={currentSize / MiB} onChange={e => sizeChange(e.target.value)} /></label>}
    {draftMode && <p className="notice">This adds a pending change only. Filesystem allocation limits still require offline verification; physical recovery execution is unavailable in this build.</p>}
    {relocation && !draftMode && <div className="notice warning" role="status"><strong>Recovery preview only</strong><p>This changes the partition’s starting position and requires copying its data. Physical recovery execution is not implemented yet, so this proposal cannot be applied.</p></div>}
    {!relocation && currentSize < p.size_bytes && <p className="panel-note">After applying, the freed space appears to the right. Click that unallocated space to give it a name and create a new drive.</p>}
    <div className="disk-operation-actions"><button className="button secondary" onClick={() => { setSide('right'); update(p.offset_bytes, p.offset_bytes + p.size_bytes); }}>Reset proposal</button><button className="button primary" disabled={!editable || !changed || !inputValid || (relocation && !draftMode)} onClick={review}>{draftMode ? 'Add pending change' : 'Review resize'}</button></div>
    <p className="panel-note">This is a proposal. Nothing changes until you review and confirm it. Windows checks the supported size and disk layout again before applying.</p>
  </>;
}

function SpaceEditor({ disk, extent, canWrite, usedLetters: occupiedLetters, onReview, onDraftExtend }: { disk: DiskDevice; extent: DiskDevice['unallocated_ranges'][number]; canWrite: boolean; usedLetters: string[]; onReview: Props['onReview']; onDraftExtend?: Props['onDraftExtend'] }) {
  const [mode, setMode] = useState<'create' | 'extend'>('create');
  const [size, setSize] = useState(String(Math.floor(extent.size_bytes / MiB)));
  const [label, setLabel] = useState('');
  const [letter, setLetter] = useState('DEFGHIJKLMNOPQRSTUVWXYZ'.split('').find(value => !occupiedLetters.includes(value)) ?? '');
  const [filesystem, setFilesystem] = useState<'NTFS' | 'exFAT'>('NTFS');
  const [targetId, setTargetId] = useState(disk.partitions.find(p => p.is_boot)?.id ?? disk.partitions.find(p => p.is_data)?.id ?? '');
  const [checking, setChecking] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const alive = useRef(true);
  useEffect(() => { alive.current = true; return () => { alive.current = false; }; }, []);
  const target = disk.partitions.find(p => p.id === targetId);
  const route = target ? spaceRoute(disk, target, extent.offset_bytes) : null;
  const numeric = Number(size);
  const valid = /^\d+$/.test(size) && Number.isSafeInteger(numeric * MiB) && numeric >= 32 && numeric * MiB <= extent.size_bytes;
  const usedLetters = new Set(occupiedLetters);
  async function reviewExtension() {
    if (!target || !route || checking || route.requiresRelocation) return;
    setChecking(true); setError(null);
    try {
      const assessment = await command<DiskResizeAssessment>('inspect_disk_resize', { diskId: disk.id, partitionId: target.id });
      if (!alive.current) return;
      if (assessment.disk_id !== disk.id || !onlineResizeRange(target, assessment)) throw new Error(assessment.blocked_reason || 'The resize range changed. Close the editor and refresh the disk map.');
      const size = Math.min(assessment.max_size_bytes!, Math.floor((target.size_bytes + route.gapSize) / MiB) * MiB);
      if (size <= target.size_bytes) throw new Error('Windows did not report usable expansion space for this volume.');
      onReview({ disk_id: disk.id, partition_id: target.id, operation: 'resize', size_bytes: size, offset_bytes: null, drive_letter: null, filesystem: null, label: null });
    } catch (e) { if (alive.current) setError(errorMessage(e)); }
    finally { if (alive.current) setChecking(false); }
  }
  return <>
    <p>{bytes(extent.size_bytes)} of unallocated space. This space does not contain a drive yet.</p>
    <div className="segmented" role="group" aria-label="Unallocated space action"><button disabled={checking} aria-pressed={mode === 'create'} onClick={() => { setMode('create'); setError(null); }}>Create a drive</button><button disabled={checking} aria-pressed={mode === 'extend'} onClick={() => { setMode('extend'); setError(null); }}>Extend another drive</button></div>
    {error && <p className="notice warning" role="alert">{error}</p>}
    {onDraftExtend && mode === 'extend' && <button className="button primary" disabled={!canWrite || !target} onClick={() => { if (target) onDraftExtend(target.id, extent.offset_bytes); }}>Add pending extension</button>}
    {mode === 'create' ? <>
      <div className="disk-tools-form"><label>Drive name<input aria-label="New drive name" maxLength={filesystem === 'NTFS' ? 32 : 15} value={label} disabled={!canWrite || !!disk.readonly_reason} onChange={e => setLabel(e.target.value)} /></label><label>Drive size (MiB)<input aria-label="New drive size (MiB)" type="number" min={32} max={Math.floor(extent.size_bytes / MiB)} step={1} value={size} disabled={!canWrite || !!disk.readonly_reason} onChange={e => setSize(e.target.value)} /></label><label>Drive letter<select aria-label="Popup drive letter" value={letter} disabled={!canWrite || !!disk.readonly_reason} onChange={e => setLetter(e.target.value)}><option value="">No drive letter</option>{'DEFGHIJKLMNOPQRSTUVWXYZ'.split('').map(value => <option key={value} value={value} disabled={usedLetters.has(value)}>{value}:</option>)}</select></label><label>Filesystem<select aria-label="Popup filesystem" value={filesystem} disabled={!canWrite || !!disk.readonly_reason} onChange={e => { setFilesystem(e.target.value as typeof filesystem); setLabel(''); }}><option>NTFS</option>{!onDraftExtend && <option>exFAT</option>}</select></label></div>
      {extent.size_bytes >= 32 * MiB && <label className="partition-size-control">New drive size slider<input aria-label="New drive size slider" type="range" min={32} max={Math.floor(extent.size_bytes / MiB)} step={1} disabled={!canWrite || !!disk.readonly_reason} value={valid ? numeric : 32} onChange={e => setSize(e.target.value)} /></label>}
      <p className="panel-note">Creates and formats a new partition in this unallocated space. {valid && extent.size_bytes - numeric * MiB >= MiB ? `${bytes(extent.size_bytes - numeric * MiB)} remains unallocated to the right.` : ''}</p>
      <button className="button primary" disabled={!canWrite || !!disk.readonly_reason || !valid} onClick={() => onReview({ disk_id: disk.id, partition_id: null, operation: 'create', size_bytes: numeric * MiB, offset_bytes: extent.offset_bytes, drive_letter: letter || null, filesystem, label })}>{onDraftExtend ? 'Add pending drive' : 'Review new drive'}</button>
    </> : <>
      <label className="disk-confirm-label">Drive to extend<select aria-label="Drive to extend" disabled={checking} value={targetId} onChange={e => { setTargetId(e.target.value); setError(null); }}>{disk.partitions.filter(p => p.is_data).map(p => <option value={p.id} key={p.id}>{partitionName(p)}</option>)}</select></label>
      {route ? <div className="space-route"><h3>{route.requiresRelocation ? 'How this space would reach the drive' : 'Space is already adjacent on the right'}</h3>{route.steps.length > 0 && <ol>{route.steps.map(step => <li key={step.partitionId}>Move <strong>{step.name}</strong> {route.side === 'right' ? 'right' : 'left'} by {bytes(route.gapSize)}.{step.protection && <span className="muted"> {step.protection}; requires separate recovery support.</span>}</li>)}</ol>}<p>{route.side === 'left' ? 'Extending from the left also relocates the target partition’s data.' : `Then extend ${target ? partitionName(target) : 'the drive'} into ${bytes(route.gapSize)} of adjacent space.`}</p>{route.requiresRelocation ? <p className="notice warning">This is a layout explanation only. A tested recovery relocation engine is still required; moving data is currently unavailable. No partitions will be deleted to make room.</p> : !onDraftExtend && <button className="button primary" disabled={checking || !canWrite || !!target?.readonly_reason || !!disk.readonly_reason || target?.filesystem !== 'NTFS'} onClick={() => void reviewExtension()}>{checking ? 'Checking resize limits?' : 'Review extension'}</button>}</div> : <p className="notice warning">A simple contiguous route is not available for this layout. Multiple gaps, protected layouts, or changed geometry require a separate recovery assessment.</p>}
    </>}
  </>;
}
