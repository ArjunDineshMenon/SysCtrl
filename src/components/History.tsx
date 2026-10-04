import { useState } from 'react';
import { Download } from 'lucide-react';
import type { Snapshot } from '../types';
import { snapshotMetrics, type HistoryStore } from '../history';
import { csvCell, download, number } from '../format';
import Chart from './Chart';
import { errorMessage } from '../bridge';
export default function History({ snapshot, history }: { snapshot: Snapshot | null; history: HistoryStore }) {
  const [range, setRange] = useState(300000); const now = snapshot?.timestamp_ms ?? Date.now(); const metrics = snapshot ? snapshotMetrics(snapshot) : [];
  const [error, setError] = useState<string | null>(null);
  function exportCsv() {
    const rows: unknown[][] = [['Timestamp (UTC)', 'Metric', 'Value', 'Unit']];
    for (const m of metrics) for (const p of history.points(m.key, now - range)) rows.push([new Date(p.time).toISOString(), m.label, p.value, m.unit]);
    void download('sysctrl-history.csv', rows.map(r => r.map(csvCell).join(',')).join('\r\n'), 'text/csv;charset=utf-8').catch(e => setError(errorMessage(e)));
  }
  return <>
    {error && <div className="notice warning" role="alert">{error}</div>}
    <div className="toolbar"><div className="segmented" role="group" aria-label="History range">{[[60000, '1 minute'], [300000, '5 minutes'], [3600000, '1 hour']].map(([value, label]) => <button key={value} aria-pressed={range === value} className={range === value ? 'selected' : ''} onClick={() => setRange(Number(value))}>{label}</button>)}</div><button className="button secondary" onClick={exportCsv} disabled={!metrics.length}><Download size={15} />Export CSV</button></div>
    <p className="history-note">History is stored locally for this session. Gaps indicate missing readings; time labels follow your device clock.</p>
    <div className="history-grid">{metrics.map(m => <section key={m.key} className={`panel history-card ${m.color}`}><div className="history-card-heading"><h2>{m.label}</h2><strong>{number(m.value, m.unit, m.unit === 'MHz' ? 0 : 1)}</strong></div><Chart points={history.points(m.key, now - range)} start={now - range} end={now} label={m.label} unit={m.unit} max={m.max} color={m.color} /></section>)}</div>
    {!metrics.length && <div className="panel empty-state">History will appear when live readings arrive.</div>}
  </>;
}
