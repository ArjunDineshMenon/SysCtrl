'use client';

import { useState } from 'react';
import { Download } from 'lucide-react';
import type { Snapshot } from '@sysctrl/shared/types';
import { snapshotMetrics, type HistoryStore } from '../lib/history';
import { csvCell, download, number } from '../lib/format';
import Chart from './Chart';
import { errorMessage } from '../lib/bridge';
export default function History({ snapshot, history }: { snapshot: Snapshot | null; history: HistoryStore }) {
  const [range, setRange] = useState(300000); const [group, setGroup] = useState('overview'); const now = snapshot?.timestamp_ms ?? Date.now(); const metrics = (snapshot ? snapshotMetrics(snapshot) : []).slice(0, 96).filter(m => group === 'overview' ? m.key === 'cpu:usage' || m.key === 'ram:usage' || m.group === 'graphics' && m.key.endsWith(':usage') : m.group === group);
  const [error, setError] = useState<string | null>(null);
  function exportCsv() {
    const rows: unknown[][] = [['Timestamp (UTC)', 'Metric', 'Value', 'Unit']];
    for (const m of metrics) for (const p of history.points(m.key, now - range)) rows.push([new Date(p.time).toISOString(), m.label, p.value, m.unit]);
    void download('sysctrl-history.csv', rows.map(r => r.map(csvCell).join(',')).join('\r\n'), 'text/csv;charset=utf-8').catch(e => setError(errorMessage(e)));
  }
  return <>
    {error && <div className="notice warning" role="alert">{error}</div>}
    <div className="toolbar"><div className="segmented" role="group" aria-label="History range">{[[60000, '1 minute'], [300000, '5 minutes'], [3600000, '1 hour']].map(([value, label]) => <button key={value} aria-pressed={range === value} className={range === value ? 'selected' : ''} onClick={() => setRange(Number(value))}>{label}</button>)}</div><button className="button secondary" onClick={exportCsv} disabled={!metrics.length}><Download size={15} />Export CSV</button></div>
    <label className="inline-select history-select">Show<select aria-label="History readings" value={group} onChange={e => setGroup(e.target.value)}><option value="overview">At a glance</option><option value="processor">Processor</option><option value="memory">Memory</option><option value="graphics">Graphics</option><option value="storage">Storage</option><option value="network">Network</option></select></label>
    <p className="history-note">Up to one hour of history is kept in memory for this session. Export includes the selected readings. Gaps indicate missing readings; time labels follow your device clock.</p>
    <div className="history-grid">{metrics.map(m => <section key={m.key} className={`panel history-card ${m.color}`}><div className="history-card-heading"><h2>{m.label}</h2><strong>{number(m.value, m.unit, m.unit === 'MHz' ? 0 : 1)}</strong></div><Chart points={history.points(m.key, now - range)} start={now - range} end={now} label={m.label} unit={m.unit} max={m.max} maxGapMs={m.maxGapMs} color={m.color} /></section>)}</div>
    {!metrics.length && <div className="panel empty-state">No readings are available for this selection yet.</div>}
  </>;
}
