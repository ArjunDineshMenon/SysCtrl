'use client';

import { useDeferredValue, useEffect, useMemo, useRef, useState } from 'react';
import { Download, Search } from 'lucide-react';
import { command, errorMessage } from '../lib/bridge';
import type { ProcessReading } from '@sysctrl/shared/types';
import { csvCell, download, number } from '../lib/format';
export default function Processes() {
  const [processes, setProcesses] = useState<ProcessReading[]>([]); const [error, setError] = useState<string | null>(null);
  const [target, setTarget] = useState<ProcessReading | null>(null); const [ending, setEnding] = useState(false); const [notice, setNotice] = useState<string | null>(null);
  const dialog = useRef<HTMLDialogElement>(null); const cancelButton = useRef<HTMLButtonElement>(null);
  const [loading, setLoading] = useState(true); const [query, setQuery] = useState(''); const search = useDeferredValue(query.toLowerCase());
  const [sort, setSort] = useState<'cpu_percent' | 'memory_mb' | 'name' | 'pid'>('cpu_percent'); const [ascending, setAscending] = useState(false); const [page, setPage] = useState(0);
  useEffect(() => {
    let active = true; let timer: ReturnType<typeof setTimeout>;
    const poll = async () => {
      try { if (document.hidden) return; const data = await command<ProcessReading[]>('get_process_list'); if (active) { setProcesses(data); setError(null); } }
      catch (e) { if (active) setError(errorMessage(e)); }
      finally { if (active) { setLoading(false); timer = setTimeout(poll, 2000); } }
    }; void poll(); return () => { active = false; clearTimeout(timer); };
  }, []);
  useEffect(() => { if (target) { dialog.current?.showModal(); cancelButton.current?.focus(); } }, [target]);
  async function endTask() { if (!target) return; setEnding(true); setError(null); try {
    await command('end_process', { pid: target.pid, startTime: target.start_time }); setNotice(`An end request was sent to ${target.name}. The process may take a moment to close.`); setTarget(null);
    setProcesses(await command<ProcessReading[]>('get_process_list'));
  } catch (e) { setError(errorMessage(e)); setTarget(null); } finally { setEnding(false); } }
  const filtered = useMemo(() => processes.filter(p => `${p.name} ${p.pid} ${p.state}`.toLowerCase().includes(search)).sort((a, b) => {
    const delta = sort === 'name' ? a.name.localeCompare(b.name) : a[sort] - b[sort]; return (ascending ? 1 : -1) * delta || a.pid - b.pid;
  }), [processes, search, sort, ascending]);
  const maxPage = Math.max(0, Math.ceil(filtered.length / 100) - 1); const currentPage = Math.min(page, maxPage);
  function changeSort(key: typeof sort) { if (key === sort) setAscending(!ascending); else { setSort(key); setAscending(key === 'name'); } setPage(0); }
  function exportCsv() { void download('sysctrl-processes.csv', [['PID', 'Process', 'CPU % (one core)', 'Memory MiB', 'State'], ...filtered.map(p => [p.pid, p.name, p.cpu_percent, p.memory_mb, p.state])].map(row => row.map(csvCell).join(',')).join('\r\n'), 'text/csv;charset=utf-8').catch(e => setError(errorMessage(e))); }
  return <>
    <div className="toolbar"><label className="search-field"><Search size={16} /><input aria-label="Search processes" placeholder="Search by name or PID…" value={query} onChange={e => { setQuery(e.target.value); setPage(0); }} /></label><button className="button secondary" onClick={exportCsv} disabled={!filtered.length}><Download size={15} />Export CSV</button></div>
    {notice && <div className="notice demo" role="status">{notice}</div>}
    {error && <div className="notice warning" role="alert">{error}</div>}
    <section className="panel table-panel"><div className="panel-heading"><h2>Running apps & processes</h2><span className="muted">{filtered.length} processes · updates every 2s</span></div>
      <div className="table-scroll"><table><thead><tr>
        {([['name', 'Process'], ['pid', 'PID'], ['cpu_percent', 'CPU'], ['memory_mb', 'Memory']] as const).map(([key, label]) => <th key={key} aria-sort={sort === key ? (ascending ? 'ascending' : 'descending') : 'none'}><button onClick={() => changeSort(key)}>{label}{sort === key ? ascending ? ' ↑' : ' ↓' : ''}</button></th>)}<th>State</th><th><span className="sr-only">Action</span></th>
      </tr></thead><tbody>{filtered.slice(currentPage * 100, (currentPage + 1) * 100).map(p => <tr key={p.pid}><td className="process-name">{p.name}</td><td>{p.pid}</td><td>{number(p.cpu_percent, '%', 1)}</td><td>{number(p.memory_mb, ' MiB', 1)}</td><td><span className="badge neutral">{p.state}</span></td><td><button className="button secondary end-task" disabled={!p.can_terminate || ending} aria-label={`End ${p.name} (${p.pid})`} title={p.can_terminate ? 'Request this process to close' : 'Protected or not owned by your user'} onClick={() => { setTarget(p); setNotice(null); }}>End task</button></td></tr>)}</tbody></table></div>
      {!filtered.length && <div className="empty-state">{loading ? 'Reading processes…' : query ? 'No matching processes.' : 'No process readings available.'}</div>}
      <div className="table-footer"><span className="muted">CPU is measured per core and can exceed 100%. The first sample warms up.</span><div><button className="button secondary" disabled={currentPage === 0} onClick={() => setPage(currentPage - 1)}>Previous</button><span>{currentPage + 1} / {maxPage + 1}</span><button className="button secondary" disabled={currentPage === maxPage} onClick={() => setPage(currentPage + 1)}>Next</button></div></div>
    </section>
    <p className="panel-note">Protected system processes and processes owned by other users cannot be ended here.</p>
    {target && <dialog ref={dialog} className="confirm-dialog" aria-labelledby="end-task-title" aria-describedby="end-task-description" onCancel={e => { if (ending) e.preventDefault(); else setTarget(null); }}><h2 id="end-task-title">End {target.name}?</h2><p id="end-task-description">This closes process {target.pid}. Unsaved work may be lost. End it only if you are ready to close this app.</p><div><button ref={cancelButton} className="button secondary" disabled={ending} onClick={() => setTarget(null)}>Cancel</button><button className="button primary" disabled={ending} onClick={() => void endTask()}>{ending ? 'Closing...' : 'End task'}</button></div></dialog>}
  </>;
}
