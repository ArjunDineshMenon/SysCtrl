import { useDeferredValue, useEffect, useMemo, useState } from 'react';
import { Download, Search } from 'lucide-react';
import { command, errorMessage } from '../bridge';
import type { ProcessReading } from '../types';
import { csvCell, download, number } from '../format';
export default function Processes() {
  const [processes, setProcesses] = useState<ProcessReading[]>([]); const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true); const [query, setQuery] = useState(''); const search = useDeferredValue(query.toLowerCase());
  const [sort, setSort] = useState<'cpu_percent' | 'memory_mb' | 'name' | 'pid'>('cpu_percent'); const [ascending, setAscending] = useState(false); const [page, setPage] = useState(0);
  useEffect(() => {
    let active = true; let timer: ReturnType<typeof setTimeout>;
    const poll = async () => {
      try { const data = await command<ProcessReading[]>('get_process_list'); if (active) { setProcesses(data); setError(null); } }
      catch (e) { if (active) setError(errorMessage(e)); }
      finally { if (active) { setLoading(false); timer = setTimeout(poll, 2000); } }
    }; void poll(); return () => { active = false; clearTimeout(timer); };
  }, []);
  const filtered = useMemo(() => processes.filter(p => `${p.name} ${p.pid} ${p.state}`.toLowerCase().includes(search)).sort((a, b) => {
    const delta = sort === 'name' ? a.name.localeCompare(b.name) : a[sort] - b[sort]; return (ascending ? 1 : -1) * delta || a.pid - b.pid;
  }), [processes, search, sort, ascending]);
  const maxPage = Math.max(0, Math.ceil(filtered.length / 100) - 1); const currentPage = Math.min(page, maxPage);
  function changeSort(key: typeof sort) { if (key === sort) setAscending(!ascending); else { setSort(key); setAscending(key === 'name'); } setPage(0); }
  function exportCsv() { void download('sysctrl-processes.csv', [['PID', 'Process', 'CPU % (one core)', 'Memory MiB', 'State'], ...filtered.map(p => [p.pid, p.name, p.cpu_percent, p.memory_mb, p.state])].map(row => row.map(csvCell).join(',')).join('\r\n'), 'text/csv;charset=utf-8').catch(e => setError(errorMessage(e))); }
  return <>
    <div className="toolbar"><label className="search-field"><Search size={16} /><input aria-label="Search processes" placeholder="Search by name or PID…" value={query} onChange={e => { setQuery(e.target.value); setPage(0); }} /></label><button className="button secondary" onClick={exportCsv} disabled={!filtered.length}><Download size={15} />Export CSV</button></div>
    {error && <div className="notice warning" role="alert">{error}</div>}
    <section className="panel table-panel"><div className="panel-heading"><h2>Running processes</h2><span className="muted">{filtered.length} processes · updates every 2s</span></div>
      <div className="table-scroll"><table><thead><tr>
        {([['name', 'Process'], ['pid', 'PID'], ['cpu_percent', 'CPU'], ['memory_mb', 'Memory']] as const).map(([key, label]) => <th key={key} aria-sort={sort === key ? (ascending ? 'ascending' : 'descending') : 'none'}><button onClick={() => changeSort(key)}>{label}{sort === key ? ascending ? ' ↑' : ' ↓' : ''}</button></th>)}<th>State</th>
      </tr></thead><tbody>{filtered.slice(currentPage * 100, (currentPage + 1) * 100).map(p => <tr key={p.pid}><td className="process-name">{p.name}</td><td>{p.pid}</td><td>{number(p.cpu_percent, '%', 1)}</td><td>{number(p.memory_mb, ' MiB', 1)}</td><td><span className="badge neutral">{p.state}</span></td></tr>)}</tbody></table></div>
      {!filtered.length && <div className="empty-state">{loading ? 'Reading processes…' : query ? 'No matching processes.' : 'No process readings available.'}</div>}
      <div className="table-footer"><span className="muted">CPU is measured per core and can exceed 100%. The first sample warms up.</span><div><button className="button secondary" disabled={currentPage === 0} onClick={() => setPage(currentPage - 1)}>Previous</button><span>{currentPage + 1} / {maxPage + 1}</span><button className="button secondary" disabled={currentPage === maxPage} onClick={() => setPage(currentPage + 1)}>Next</button></div></div>
    </section>
  </>;
}
