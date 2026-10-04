import { Cpu, MemoryStick, Monitor, ArrowDownToLine, ArrowUpFromLine, Fan, HardDrive, Battery, Activity } from 'lucide-react';
import type { Snapshot, Specs } from '../types';
import { bytes, number } from '../format';
import type { HistoryStore } from '../history';
import Chart from './Chart';

interface Props { snapshot: Snapshot | null; specs: Specs | null; history: HistoryStore; onHistory: () => void }
export default function Overview({ snapshot: s, specs, history, onHistory }: Props) {
  const now = s?.timestamp_ms ?? Date.now(); const gpu = s?.gpus[0];
  const download = s?.networks.reduce<number | null>((sum, n) => n.received_bytes_per_sec == null ? sum : (sum ?? 0) + n.received_bytes_per_sec, null) ?? null;
  const upload = s?.networks.reduce<number | null>((sum, n) => n.transmitted_bytes_per_sec == null ? sum : (sum ?? 0) + n.transmitted_bytes_per_sec, null) ?? null;
  const metrics = [
    { title: 'Processor', icon: Cpu, value: s?.cpu.usage_percent, color: 'blue', key: 'cpu:usage', detail: specs?.cpu.model_name || 'CPU usage', footer: `${number(s?.cpu.temp_celsius, '°C')} · ${number(s?.cpu.freq_mhz == null ? null : s.cpu.freq_mhz / 1000, ' GHz', 2)}` },
    { title: 'Memory', icon: MemoryStick, value: s?.ram.percent, color: 'purple', key: 'ram:usage', detail: s?.ram.total_mb ? `${bytes(s.ram.used_mb * 1048576)} of ${bytes(s.ram.total_mb * 1048576)}` : 'Physical memory', footer: 'Used by apps and the system' },
    { title: 'Graphics', icon: Monitor, value: gpu?.usage_percent, color: 'green', key: `${gpu?.id}:usage`, detail: gpu?.name || 'Graphics readings unavailable', footer: gpu ? `${number(gpu.temp_celsius, '°C')} · ${gpu.vram_used_mb == null ? 'VRAM unavailable' : `${bytes(gpu.vram_used_mb * 1048576)} VRAM`}` : 'Availability depends on your driver' },
  ];
  return <>
    <div className="section-heading"><h2>Live performance</h2><button className="text-button" onClick={onHistory}>Explore history <span aria-hidden="true">↗</span></button></div>
    <div className="metric-grid">
      {metrics.map(m => <section key={m.title} className={`metric-card panel ${m.color}`}>
        <div className="metric-label"><m.icon size={17} /><h3>{m.title}</h3><span className="metric-unit">%</span></div>
        <div className="metric-value">{m.value == null ? <span className="unavailable">Unavailable</span> : <>{m.value.toFixed(1)}<small>%</small></>}</div>
        <p className="metric-detail" title={m.detail}>{m.detail}</p>
        <Chart compact points={history.points(m.key, now - 60000)} start={now - 60000} end={now} max={100} label={m.title} unit="%" color={m.color} />
        <p className="metric-footer">{m.footer}</p>
      </section>)}
      <section className="metric-card panel blue">
        <div className="metric-label"><Activity size={17} /><h3>Network</h3></div>
        <div className="network-value"><ArrowDownToLine size={18} /><strong>{bytes(download)}</strong><small>/s</small></div>
        <div className="network-upload"><ArrowUpFromLine size={14} /> {bytes(upload)}/s upload</div>
        <div className="network-interface">{s?.networks.length ? `${s.networks.length} active interface${s.networks.length === 1 ? '' : 's'}` : 'No interface readings'}</div>
        <p className="metric-footer">Current throughput · excludes loopback</p>
      </section>
    </div>
    <div className="overview-grid">
      <section className="panel storage-panel"><div className="panel-heading"><h2><HardDrive size={18} />Storage</h2><span className="muted">Mounted volumes</span></div>
        {s?.disks.length ? s.disks.map(d => { const percent = d.total_bytes ? d.used_bytes / d.total_bytes * 100 : null;
          return <div className="disk-row" key={d.id}>
            <div className="disk-icon"><HardDrive size={21} /></div><div className="disk-info"><div className="disk-name"><strong>{d.mount || d.device}</strong><span>{number(percent, '%')}</span></div>
              <p>{d.model || d.device}</p><div className="progress-track"><div className={percent != null && percent > 90 ? 'warning' : ''} style={{ width: `${Math.min(percent ?? 0, 100)}%` }} /></div>
              <div className="disk-meta"><span>{bytes(d.used_bytes)} used of {bytes(d.total_bytes)}</span><span>{d.read_rate_mbps == null ? 'I/O unavailable' : `${number(d.read_rate_mbps, ' MB/s', 1)} read`}</span></div>
            </div></div>;
        }) : <div className="empty-state">Storage readings are not available yet.</div>}
      </section>
      <section className="panel"><div className="panel-heading"><h2><Fan size={18} />Cooling</h2><span className="badge neutral">Read-only</span></div>
        {s?.fans.length ? <div className="fan-list">{s.fans.map(f => <div key={f.id}><span>{f.label}</span><strong>{number(f.rpm, ' RPM')}</strong></div>)}</div> : <div className="empty-state">No fan sensors exposed by this hardware or driver.</div>}
        <p className="panel-note">Your computer manages fan speeds automatically. SysCtrl monitors cooling without changing it.</p>
      </section>
    </div>
    {s?.batteries.map((b, i) => <section key={i} className="panel battery-panel"><Battery size={20} /><strong>{number(b.percent, '%')} battery</strong><span>{b.state}</span><span className="muted">Health: {number(b.health_percent, '%')}</span></section>)}
    <section className="device-strip"><div className="device-symbol"><Monitor size={22} /></div><div><strong>{specs?.host.hostname || 'This computer'}</strong><p>{specs ? `${specs.host.distro} ${specs.host.distro_version || ''} · ${specs.host.arch}` : 'Hardware information is loading'}</p></div><span className="muted">Local monitoring · no account required</span></section>
  </>;
}
