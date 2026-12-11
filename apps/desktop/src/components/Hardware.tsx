'use client';

import { Cpu, MemoryStick, Monitor, HardDrive, CircuitBoard } from 'lucide-react';
import type { Snapshot, Specs } from '@sysctrl/shared/types';
import { bytes, number } from '../lib/format';
interface Props { specs: Specs | null; snapshot: Snapshot | null; error: string | null; onRetry: () => void }
function Details({ values }: { values: [string, string | number | null | undefined][] }) { return <dl className="details">{values.map(([label, value]) => <div key={label}><dt>{label}</dt><dd>{value ?? 'Unavailable'}</dd></div>)}</dl>; }
export default function Hardware({ specs: s, snapshot, error, onRetry }: Props) {
  return <>
    {error && <div className="notice warning" role="alert">{error} <button className="text-button" onClick={onRetry}>Retry</button></div>}
    <div className="hardware-grid">
      <section className="panel"><div className="panel-heading"><h2><Cpu size={18} />Processor</h2></div><h3 className="hardware-name">{s?.cpu.model_name || 'Processor details unavailable'}</h3><Details values={[
        ['Physical cores', s?.cpu.physical_cores], ['Logical threads', s?.cpu.logical_threads], ['Base clock', number(s?.cpu.base_clock_mhz, ' MHz')], ['Maximum clock', number(s?.cpu.max_clock_mhz, ' MHz')], ['L3 cache', number(s?.cpu.cache_l3_mb, ' MiB', 1)], ['Current clock', number(snapshot?.cpu.freq_mhz, ' MHz')], ['Temperature', number(snapshot?.cpu.temp_celsius, '°C')],
      ]} /></section>
      <section className="panel"><div className="panel-heading"><h2><MemoryStick size={18} />Memory</h2></div><h3 className="hardware-name">{s?.ram.total_mb ? bytes(s.ram.total_mb * 1048576) : 'Capacity unavailable'}</h3><Details values={[
        ['Type', s?.ram.type], ['Speed', number(s?.ram.speed_mhz, ' MT/s')], ['Populated slots', s?.ram.slots_used], ['Total slots', s?.ram.slots_total],
      ]} /><p className="panel-note">DIMM details may be unavailable without privileged firmware access. SysCtrl does not request elevated access for monitoring.</p></section>
      <section className="panel"><div className="panel-heading"><h2><CircuitBoard size={18} />Motherboard</h2></div><Details values={[
        ['Vendor', s?.board.vendor], ['Model', s?.board.model], ['BIOS version', s?.board.bios_version], ['BIOS date', s?.board.bios_date],
      ]} /></section>
      <section className="panel"><div className="panel-heading"><h2><Monitor size={18} />Operating system</h2></div><Details values={[
        ['Computer', s?.host.hostname], ['OS', s?.host.distro], ['Version', s?.host.distro_version], ['Kernel', s?.host.kernel], ['Architecture', s?.host.arch],
      ]} /></section>
    </div>
    <div className="section-heading"><h2>Graphics hardware</h2><span className="muted">Driver-dependent telemetry</span></div>
    {snapshot?.gpus.length ? <div className="hardware-grid">{snapshot.gpus.map(g => <section key={g.id} className="panel"><div className="panel-heading"><h2><Monitor size={18} />{g.name}</h2></div><Details values={[
      ['Type', g.is_integrated === null ? 'Unknown' : g.is_integrated ? 'Integrated' : 'Discrete'], ['VRAM capacity', g.vram_total_mb == null ? null : bytes(g.vram_total_mb * 1048576)], ['Clock', number(g.clock_mhz, ' MHz')], ['Temperature', number(g.temp_celsius, '°C')],
    ]} /></section>)}</div> : <section className="panel empty-state">No supported GPU sensor was detected. Core CPU, memory, disk, and process monitoring can still be used.</section>}
    <div className="section-heading"><h2>Storage hardware</h2></div><section className="panel table-panel"><div className="table-scroll"><table><thead><tr><th>Device</th><th>Mount</th><th>Capacity</th><th>Type</th></tr></thead><tbody>{s?.disks.map(d => <tr key={`${d.device}:${d.mount}`}><td><HardDrive size={14} /> {d.model || d.device}</td><td>{d.mount || 'Unavailable'}</td><td>{bytes(d.total_bytes)}</td><td>{d.disk_type || 'Unknown'}</td></tr>)}</tbody></table></div></section>
  </>;
}
