'use client';

import { useState } from 'react';
import dynamic from 'next/dynamic';
import { Cpu, MemoryStick, Monitor, ArrowDownToLine, ArrowUpFromLine, Fan, HardDrive, Battery } from 'lucide-react';
import type { Snapshot, Specs } from '@sysctrl/shared/types';
import { bytes, number } from '../lib/format';
import type { HistoryStore } from '../lib/history';
import Chart from './Chart';
const Hardware = dynamic(() => import('./Hardware'), { ssr: false, loading: () => <p className="muted">Loading hardware details…</p> });
interface Props { snapshot: Snapshot | null; specs: Specs | null; history: HistoryStore; onHistory: () => void; onStorage: () => void; specError: string | null; onRetrySpecs: () => void }
export default function Overview({ snapshot: s, specs, history, onHistory, onStorage, specError, onRetrySpecs }: Props) {
  const [gpuId, setGpuId] = useState(''); const [hardwareOpen, setHardwareOpen] = useState(false); const [coresOpen, setCoresOpen] = useState(false);
  const now = s?.timestamp_ms ?? Date.now(); const gpu = s?.gpus.find(g => g.id === gpuId) ?? s?.gpus[0];
  const download = s?.networks.reduce<number | null>((sum, n) => n.received_bytes_per_sec == null ? sum : (sum ?? 0) + n.received_bytes_per_sec, null) ?? null;
  const upload = s?.networks.reduce<number | null>((sum, n) => n.transmitted_bytes_per_sec == null ? sum : (sum ?? 0) + n.transmitted_bytes_per_sec, null) ?? null;
  const metrics = [
    { title: 'Processor', icon: Cpu, value: s?.cpu.usage_percent, color: 'blue', key: 'cpu:usage', detail: 'How busy your processor is', footer: `${number(s?.cpu.temp_celsius, '°C')} · ${number(s?.cpu.freq_mhz == null ? null : s.cpu.freq_mhz / 1000, ' GHz', 2)}` },
    { title: 'Memory', icon: MemoryStick, value: s?.ram.percent, color: 'purple', key: 'ram:usage', detail: 'Space in use by apps and your system', footer: s?.ram.total_mb ? `${bytes(s.ram.used_mb * 1048576)} of ${bytes(s.ram.total_mb * 1048576)}` : 'Capacity unavailable' },
    { title: 'Graphics', icon: Monitor, value: gpu?.usage_percent, color: 'green', key: `${gpu?.id}:usage`, detail: gpu?.name || 'No supported graphics readings', footer: gpu ? `${number(gpu.temp_celsius, '°C')} · ${gpu.vram_used_mb == null ? 'Video memory unavailable' : `${bytes(gpu.vram_used_mb * 1048576)} video memory used`}` : 'Availability depends on your driver' },
  ];
  return <>
    <div className="section-heading first-section"><h2>Right now</h2><button className="text-button" onClick={onHistory}>View history <span aria-hidden="true" >↗</span></button></div>
    {s && ((s.ram.percent ?? 0) >= 90 || (s.cpu.usage_percent ?? 0) >= 90) && <div className="notice warning">{(s.ram.percent ?? 0) >= 90 ? 'Memory is nearly full. Activity shows which apps are using the most.' : 'Your processor is busy. Activity shows what is running.'}</div>}
    <div className="metric-grid home-metrics">
      {metrics.map(m => <section key={m.title} className={`metric-card panel ${m.color}`}>
        <div className="metric-label"><m.icon size={17} /><h3>{m.title}</h3></div>
        <div className="metric-value">{m.value == null ? <span className="unavailable">Unavailable</span> : <>{m.value.toFixed(0)}<small>%</small></>}</div>
        <p className="metric-detail" title={m.detail}>{m.detail}</p>
        <Chart compact points={history.points(m.key, now - 60000)} start={now - 60000} end={now} max={100} label={m.title} unit="%" color={m.color} />
        <p className="metric-footer">{m.footer}</p>
      </section>)}
    </div>
    {s && s.gpus.length > 1 && <label className="inline-select">Graphics card<select aria-label="Graphics card" value={gpu?.id ?? ''} onChange={e => setGpuId(e.target.value)}>{s.gpus.map(g => <option key={g.id} value={g.id}>{g.name}</option>)}</select></label>}
    <div className="home-summary">
      <section className="panel"><div className="panel-heading"><h2><HardDrive size={18} />Storage space</h2><button className="text-button" onClick={onStorage}>Open storage</button></div>
        {s?.disks.length ? s.disks.slice(0, 3).map(d => { const percent = d.total_bytes ? d.used_bytes / d.total_bytes * 100 : null; return <div className="home-volume" key={d.id}><div><strong>{d.mount || d.device}</strong><span>{bytes(Math.max(0, d.total_bytes - d.used_bytes))} free</span></div><div className="progress-track" role="img" aria-label={`${d.mount || d.device}: ${number(percent, '%')} used`}><div className={percent != null && percent >= 90 ? 'warning' : ''} style={{ width: `${Math.max(0, Math.min(percent ?? 0, 100))}%` }} /></div></div>; }) : <p className="muted">Storage readings are not available yet.</p>}
        {s && s.disks.length > 3 && <p className="panel-note">{s.disks.length - 3} more volumes in Storage</p>}
      </section>
      <section className="panel"><div className="panel-heading"><h2><ArrowDownToLine size={18} />Internet & network</h2></div><div className="network-summary"><div><ArrowDownToLine size={17} /><strong>{bytes(download)}<small>/s</small></strong><span>Receiving</span></div><div><ArrowUpFromLine size={17} /><strong>{bytes(upload)}<small>/s</small></strong><span>Sending</span></div></div><p className="panel-note">Current traffic across network interfaces. Includes local network traffic.</p></section>
    </div>
    {s?.batteries.map((b, i) => <section key={i} className="panel battery-panel"><Battery size={20} /><strong>{number(b.percent, '%')} battery</strong><span>{b.state}</span>{b.health_percent != null && <span className="muted">Battery health: {number(b.health_percent, '%')}</span>}</section>)}
    <details className="disclosure panel" onToggle={e => setCoresOpen(e.currentTarget.open)}><summary><Cpu size={18} /><span>Processor cores</span><span className="muted">{s?.cpu.core_count || '—'} logical cores</span></summary>{coresOpen && <><p className="panel-note">Each logical core can work on a separate task. The percentage shows how busy it is.</p><div className="core-grid">{s?.cpu.cores?.slice(0, 128).map(c => <div key={c.index} className="core-tile"><span>Core {c.index + 1}</span><strong>{number(c.usage_percent, '%')}</strong><div className="progress-track"><div style={{ width: `${Math.max(0, Math.min(c.usage_percent ?? 0, 100))}%` }} /></div></div>)}</div>{!s?.cpu.cores?.length && <p className="panel-note">Per-core readings are unavailable.</p>}{s && s.cpu.cores?.length > 128 && <p className="panel-note">Showing the first 128 logical cores.</p>}</>}</details>
    <details className="disclosure panel"><summary><Fan size={18} /><span>Cooling</span><span className="muted">Managed by your computer</span></summary>{s?.fans.length ? <div className="fan-list">{s.fans.map(f => <div key={f.id}><span>{f.label}</span><strong>{number(f.rpm, ' RPM')}</strong></div>)}</div> : <p className="panel-note">No fan sensors are exposed by this hardware or driver.</p>}<p className="panel-note">SysCtrl reads fan speeds without changing them.</p></details>
    <details className="disclosure hardware-disclosure" onToggle={e => setHardwareOpen(e.currentTarget.open)}><summary><Monitor size={18} /><span>About this computer</span><span className="muted">{specs?.host.distro || 'Hardware details'}</span></summary>{hardwareOpen && <div className="disclosure-content"><Hardware specs={specs} snapshot={s} error={specError} onRetry={onRetrySpecs} /></div>}</details>
  </>;
}
