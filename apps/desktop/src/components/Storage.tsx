'use client';

import { useCallback, useEffect, useState } from 'react';
import dynamic from 'next/dynamic';
import { FolderSearch, HardDrive, Folder, File, Square, RefreshCw } from 'lucide-react';
import { command, demo, errorMessage } from '../lib/bridge';
import { bytes, number } from '../lib/format';
import type { HistoryStore } from '../lib/history';
import type { Snapshot, StorageItem, StorageScan } from '@sysctrl/shared/types';
import Chart from './Chart';
const DiskManager = dynamic(() => import('./DiskManager'), { ssr: false, loading: () => <div className="panel empty-state">Opening disk management...</div> });
export default function Storage({ snapshot, history, onDiskBusy }: { snapshot: Snapshot | null; history: HistoryStore; onDiskBusy: (busy: boolean) => void }) {
  const [tab, setTab] = useState<'space' | 'partitions'>('space');
  const [busy, setBusy] = useState(false);
  useEffect(() => { onDiskBusy(busy); }, [busy, onDiskBusy]);
  return <><div className="section-tabs" role="group" aria-label="Storage sections"><button disabled={busy} className={tab === 'space' ? 'selected' : ''} aria-pressed={tab === 'space'} onClick={() => setTab('space')}>Space & files</button><button disabled={busy} className={tab === 'partitions' ? 'selected' : ''} aria-pressed={tab === 'partitions'} onClick={() => setTab('partitions')}>Disk management</button></div>{tab === 'space' ? <Space snapshot={snapshot} history={history} /> : <DiskManager onBusyChange={setBusy} />}</>;
}
function Space({ snapshot, history }: { snapshot: Snapshot | null; history: HistoryStore }) {
  const [scan, setScan] = useState<StorageScan | null>(null); const [busy, setBusy] = useState(false); const [error, setError] = useState<string | null>(null);
  const [results, setResults] = useState<'folders' | 'files'>('folders'); const [volumeId, setVolumeId] = useState('');
  const applyScan = useCallback((next: StorageScan | null) => {
    setScan(previous => {
      if (!next) return previous;
      if (previous && (next.scan_id < previous.scan_id || next.scan_id === previous.scan_id && (next.elapsed_ms < previous.elapsed_ms || previous.status !== 'running' && next.status === 'running'))) return previous;
      return next;
    });
  }, []);
  useEffect(() => {
    let active = true; let timer: ReturnType<typeof setTimeout>;
    async function poll() { try { if (document.hidden) return; const current = await command<StorageScan | null>('get_storage_scan'); if (active) applyScan(current); } catch (e) { if (active) setError(errorMessage(e)); } finally { if (active) timer = setTimeout(poll, 1000); } }
    void poll(); return () => { active = false; clearTimeout(timer); };
  }, [applyScan]);
  async function start() { setBusy(true); setError(null); try { applyScan(await command<StorageScan | null>('start_storage_scan')); } catch (e) { setError(errorMessage(e)); } finally { setBusy(false); } }
  async function cancel() { if (!scan) return; setBusy(true); try { await command('cancel_storage_scan', { scanId: scan.scan_id }); applyScan(await command<StorageScan | null>('get_storage_scan')); } catch (e) { setError(errorMessage(e)); } finally { setBusy(false); } }
  const volume = snapshot?.disks.find(d => d.id === volumeId) ?? snapshot?.disks[0]; const now = snapshot?.timestamp_ms ?? Date.now();
  const items = scan ? results === 'folders' ? scan.largest_folders : scan.largest_files : []; const running = scan?.status === 'running';
  return <>
    <section className="panel volume-panel"><div className="panel-heading"><h2><HardDrive size={18} />Your volumes</h2><span className="muted">Mounted storage</span></div>
      {snapshot?.disks.length ? snapshot.disks.map(d => { const percent = d.total_bytes ? d.used_bytes / d.total_bytes * 100 : null; return <div className="disk-row" key={d.id}><div className="disk-icon"><HardDrive size={21} /></div><div className="disk-info"><div className="disk-name"><strong>{d.mount || d.device}</strong><span>{bytes(Math.max(0, d.total_bytes - d.used_bytes))} free</span></div><p>{d.model || d.device}</p><div className="progress-track" role="img" aria-label={`${d.mount || d.device}: ${number(percent, '%')} used`}><div className={percent != null && percent >= 90 ? 'warning' : ''} style={{ width: `${Math.max(0, Math.min(percent ?? 0, 100))}%` }} /></div><div className="disk-meta"><span>{bytes(d.used_bytes)} used of {bytes(d.total_bytes)}</span><span>{number(percent, '%')} used</span></div></div></div>; }) : <div className="empty-state">Storage readings are not available yet.</div>}
      <p className="panel-note">Volumes can share a physical drive. These are mounted volumes, not a physical partition map.</p>
    </section>
    {volume && <details className="disclosure panel"><summary><HardDrive size={18} /><span>Drive activity</span><span className="muted">Last minute</span></summary><label className="inline-select">Volume<select aria-label="Activity volume" value={volume.id} onChange={e => setVolumeId(e.target.value)}>{snapshot?.disks.map(d => <option key={d.id} value={d.id}>{d.mount || d.device}</option>)}</select></label><div className="history-grid"><section className="history-card blue"><div className="history-card-heading"><h3>Reading</h3><strong>{number(volume.read_rate_mbps, ' MB/s', 1)}</strong></div><Chart points={history.points(`${volume.id}:read`, now - 60000)} start={now - 60000} end={now} label="Drive read rate" maxGapMs={6500} unit=" MB/s" /></section><section className="history-card purple"><div className="history-card-heading"><h3>Writing</h3><strong>{number(volume.write_rate_mbps, ' MB/s', 1)}</strong></div><Chart points={history.points(`${volume.id}:write`, now - 60000)} start={now - 60000} end={now} label="Drive write rate" maxGapMs={6500} unit=" MB/s" color="purple" /></section></div><p className="panel-note">Rates may describe the shared physical drive. Some filesystems and virtual drives do not provide activity readings.</p></details>}
    <section className="panel analyzer-panel"><div className="panel-heading"><h2><FolderSearch size={18} />Find large folders</h2>{running ? <button className="button secondary" disabled={busy} onClick={() => void cancel()}><Square size={13} />Stop scan</button> : <button className="button primary" disabled={busy} onClick={() => void start()}>{scan ? <RefreshCw size={15} /> : <FolderSearch size={15} />}{busy ? 'Opening…' : demo ? 'Preview scan' : 'Choose a folder'}</button>}</div><p className="muted">Choose a folder to see what takes up space. Scanning reads files without changing or deleting them.</p>
      {error && <div className="notice warning scan-error" role="alert">{error}</div>}
      {scan ? <><div className="scan-summary" role="status"><div><strong>{running ? 'Scanning your folder…' : scan.status === 'complete' ? 'Scan complete' : scan.status === 'cancelled' ? 'Scan stopped' : scan.status === 'limited' ? 'Scan limit reached' : 'Scan could not finish'}</strong><p className="scan-root">{scan.root}</p></div><div><strong>{bytes(scan.total_bytes)}</strong><p>{scan.scanned_files.toLocaleString()} files · {(scan.elapsed_ms / 1000).toFixed(0)}s</p></div></div>
        {scan.message && <p className="panel-note">{scan.message}</p>}
        <div className="section-tabs compact-tabs" role="group" aria-label="Storage scan results">{(['folders', 'files'] as const).map(id => <button key={id} className={results === id ? 'selected' : ''} aria-pressed={results === id} onClick={() => setResults(id)}>Largest {id}</button>)}</div>
        {items.length ? <div className="scan-results">{items.map(item => <ScanRow key={item.path} item={item} folder={results === 'folders'} total={scan.total_bytes} />)}</div> : <div className="empty-state">{running ? 'Results will appear as folders are measured.' : 'No matching entries were measured.'}</div>}
        <details className="scan-details"><summary>About these results</summary><p>Sizes are logical file sizes. Hard links, compressed files, sparse files, and changing contents can differ from actual disk use. Folder totals describe direct children of the selected folder.</p><p>{scan.inaccessible_entries.toLocaleString()} inaccessible entries · {scan.skipped_links.toLocaleString()} links skipped · {scan.depth_limited.toLocaleString()} folders beyond the depth limit</p><p>Scans stop after 60 seconds or 250,000 entries. Partial rows are marked. Nothing is deleted automatically.</p></details>
      </> : <div className="scan-placeholder"><FolderSearch size={28} /><p>{demo ? 'Preview an example scan using synthetic data.' : 'Start with Downloads or another folder you want to understand.'}</p></div>}
    </section>
  </>;
}
function ScanRow({ item, folder, total }: { item: StorageItem; folder: boolean; total: number }) {
  return <div className="scan-row">{folder ? <Folder size={17} /> : <File size={17} />}<div className="scan-item"><div><strong>{item.name}</strong>{!item.complete && <span className="badge neutral">Partial</span>}<span>{bytes(item.bytes)}</span></div><p title={item.path}>{item.path}</p><div className="progress-track"><div style={{ width: `${Math.min(total ? item.bytes / total * 100 : 0, 100)}%` }} /></div></div></div>;
}
