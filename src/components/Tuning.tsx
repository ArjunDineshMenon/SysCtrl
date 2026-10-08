import { useCallback, useEffect, useRef, useState } from 'react';
import { Gauge, Monitor, RefreshCw, ShieldCheck } from 'lucide-react';
import { command, demo, errorMessage } from '../bridge';
import type { Capabilities, GpuTuningDevice, Snapshot, TuningAction, TuningResult, TuningStatus } from '../types';
import { number } from '../format';

interface PendingChange { device: GpuTuningDevice; action: TuningAction; description: string }
export default function Tuning({ snapshot, capabilities }: { snapshot: Snapshot | null; capabilities: Capabilities | null }) {
  const [status, setStatus] = useState<TuningStatus | null>(null);
  const [loading, setLoading] = useState(true); const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null); const [result, setResult] = useState<TuningResult | null>(null);
  const [pending, setPending] = useState<PendingChange | null>(null); const [acknowledged, setAcknowledged] = useState(false);
  const dialog = useRef<HTMLDialogElement>(null); const cancel = useRef<HTMLButtonElement>(null);
  const refresh = useCallback(async () => {
    setLoading(true); setError(null);
    try { setStatus(await command<TuningStatus>('get_tuning_status')); }
    catch (e) { setError(errorMessage(e)); } finally { setLoading(false); }
  }, []);
  useEffect(() => { void refresh(); }, [refresh]);
  useEffect(() => { if (pending) { setAcknowledged(false); dialog.current?.showModal(); cancel.current?.focus(); } }, [pending]);
  async function apply() {
    if (!pending || !acknowledged) return;
    setBusy(true); setError(null); setResult(null);
    try {
      const next = await command<TuningResult>('apply_gpu_tuning', { request: { device_id: pending.device.device_id, acknowledge_risk: true, action: pending.action } });
      setResult(next); setPending(null); await refresh();
    } catch (e) { setPending(null); await refresh(); setError(errorMessage(e)); }
    finally { setBusy(false); }
  }
  const writable = !demo && !!capabilities?.administrator && status?.platform === 'windows';
  return <>
    <section className="panel"><div className="panel-heading"><h2><Gauge size={18} />Graphics tuning</h2><button className="button secondary" disabled={loading || busy} onClick={() => void refresh()}><RefreshCw size={15} />{loading ? 'Checking...' : 'Refresh hardware'}</button></div>
      <p className="muted">Adjust power and clocks on supported NVIDIA graphics cards. Each card and driver decides which controls are available. Changes are applied only when you confirm them.</p>
      <p className="panel-note">Windows first · Experimental controls · Driver {status?.driver_version ?? 'not detected'}</p>
    </section>
    {error && <div className="notice warning" role="alert">{error}</div>}
    {status?.message && <div className="notice" role="status">{status.message}</div>}
    {!writable && !demo && status?.platform === 'windows' && <p className="notice warning">Reopen SysCtrl as administrator to apply tuning changes.</p>}
    {result && <section className="panel" aria-live="polite"><h2>{result.message}</h2><ul className="operation-steps">{result.steps.map((step, index) => <li key={index}>{step.success ? '✓' : '—'} {step.action}: {step.message}</li>)}</ul></section>}
    {loading && !status && <div className="panel empty-state" role="status">Checking the graphics driver...</div>}
    {status && !status.devices.length && <div className="panel empty-state">No supported NVIDIA tuning device was detected. Intel, AMD, and CPU tuning are not available in this version.</div>}
    {status?.devices.map(device => <DeviceControls key={device.device_id} device={device} disabled={!writable || busy || loading} onChange={(action, description) => setPending({ device, action, description })} />)}
    <details className="panel disclosure"><summary><ShieldCheck size={18} /><span>Limits & recovery</span></summary><div className="disclosure-content"><p>Clock changes can cause instability, a driver reset, or lost work. Save your work first. The driver-reported range is a technical limit, not a guarantee of stability.</p><p>Restore driver defaults resets supported clock offsets, clock locks, and the default power limit. A partially failed reset is reported; refresh the readings and restart your computer if recovery is needed.</p><p>Voltage curves, manual fans, CPU overclocking, automatic startup profiles, and paid licensing are not implemented. Lowering a power limit is not undervolting. Pro is not yet for sale.</p></div></details>
    <section className="panel"><div className="panel-heading"><h2>Processor readings</h2><span className="badge neutral">Monitoring</span></div><dl className="details"><div><dt>Current clock</dt><dd>{number(snapshot?.cpu.freq_mhz, ' MHz')}</dd></div><div><dt>Temperature</dt><dd>{number(snapshot?.cpu.temp_celsius, '°C')}</dd></div></dl></section>
    {pending && <dialog ref={dialog} className="confirm-dialog" aria-labelledby="tuning-confirm-title" onCancel={e => { if (busy) e.preventDefault(); else setPending(null); }}><h2 id="tuning-confirm-title">Apply graphics change?</h2><p>{pending.device.name}<br />{pending.description}</p><label className="acknowledgement"><input type="checkbox" checked={acknowledged} disabled={busy} onChange={e => setAcknowledged(e.target.checked)} /><span>I saved my work and understand this can cause instability.</span></label><div><button ref={cancel} className="button secondary" disabled={busy} onClick={() => setPending(null)}>Cancel</button><button className="button primary" disabled={busy || !acknowledged} onClick={() => void apply()}>{busy ? 'Applying...' : 'Apply change'}</button></div></dialog>}
  </>;
}
function DeviceControls({ device, disabled, onChange }: { device: GpuTuningDevice; disabled: boolean; onChange: (action: TuningAction, description: string) => void }) {
  const [power, setPower] = useState(''); const [graphics, setGraphics] = useState(''); const [memory, setMemory] = useState('');
  const [graphicsLock, setGraphicsLock] = useState(''); const [memoryLock, setMemoryLock] = useState('');
  useEffect(() => { setPower(device.power ? String(device.power.current_mw / 1000) : ''); setGraphics(String(device.graphics_offset?.current_mhz ?? '')); setMemory(String(device.memory_offset?.current_mhz ?? '')); setGraphicsLock(''); setMemoryLock(''); }, [device]);
  const valid = (text: string, min: number, max: number, integer = false) => text.trim() !== '' && Number.isFinite(Number(text)) && Number(text) >= min && Number(text) <= max && (!integer || Number.isInteger(Number(text)));
  const controls = !!(device.power || device.graphics_offset || device.memory_offset || device.graphics_lock_mhz.length || device.memory_lock_mhz.length);
  return <section className="panel tuning-device"><div className="panel-heading"><h2><Monitor size={18} />{device.name}</h2><span className="badge neutral">{controls ? 'Driver controls' : 'Monitoring only'}</span></div>
    <dl className="details"><div><dt>Graphics clock</dt><dd>{number(device.graphics_clock_mhz, ' MHz')}</dd></div><div><dt>Memory clock</dt><dd>{number(device.memory_clock_mhz, ' MHz')}</dd></div></dl>
    {device.power && <div className="setting-row tuning-control"><div><label htmlFor={`${device.device_id}-power`}><strong>Power limit</strong></label><p>{device.power.min_mw / 1000}–{device.power.max_mw / 1000} W · Default {device.power.default_mw / 1000} W</p></div><div className="control-input"><input id={`${device.device_id}-power`} aria-label={`${device.name} power limit in watts`} type="number" step="any" min={device.power.min_mw / 1000} max={device.power.max_mw / 1000} value={power} disabled={disabled} onChange={e => setPower(e.target.value)} /><span>W</span><button className="button secondary" disabled={disabled || !valid(power, device.power.min_mw / 1000, device.power.max_mw / 1000) || Math.round(Number(power) * 1000) === device.power.current_mw} onClick={() => onChange({ kind: 'power_limit', milliwatts: Math.round(Number(power) * 1000) }, `Power limit: ${device.power!.current_mw / 1000} W → ${power} W`)}>Review</button></div></div>}
    {([['graphics_offset', 'Graphics clock offset', graphics, setGraphics], ['memory_offset', 'Memory clock offset', memory, setMemory]] as const).map(([kind, label, value, setter]) => { const range = device[kind]; return range && <div className="setting-row tuning-control" key={kind}><div><label htmlFor={`${device.device_id}-${kind}`}><strong>{label}</strong></label><p>{range.min_mhz}–{range.max_mhz} MHz · Current {range.current_mhz} MHz</p></div><div className="control-input"><input id={`${device.device_id}-${kind}`} type="number" step={1} min={range.min_mhz} max={range.max_mhz} value={value} disabled={disabled} onChange={e => setter(e.target.value)} /><span>MHz</span><button className="button secondary" disabled={disabled || !valid(value, range.min_mhz, range.max_mhz, true) || Number(value) === range.current_mhz} onClick={() => onChange({ kind, mhz: Number(value) }, `${label}: ${range.current_mhz} MHz → ${value} MHz`)}>Review</button></div></div>; })}
    {!!(device.graphics_lock_mhz.length || device.memory_lock_mhz.length) && <details className="tuning-locks"><summary>Advanced clock locks</summary><p className="muted">Hold a supported clock instead of letting the driver choose freely. Higher clocks can increase heat and power use.</p>{([['graphics_lock', 'Graphics clock lock', device.graphics_lock_mhz, graphicsLock, setGraphicsLock], ['memory_lock', 'Memory clock lock', device.memory_lock_mhz, memoryLock, setMemoryLock]] as const).map(([kind, label, clocks, value, setter]) => !!clocks.length && <div className="setting-row tuning-control" key={kind}><label htmlFor={`${device.device_id}-${kind}`}>{label}</label><div className="control-input"><select id={`${device.device_id}-${kind}`} value={value} disabled={disabled} onChange={e => setter(e.target.value)}><option value="">Choose clock</option>{clocks.map(mhz => <option key={mhz} value={mhz}>{mhz} MHz</option>)}</select><button className="button secondary" disabled={disabled || !value} onClick={() => onChange({ kind, min_mhz: Number(value), max_mhz: Number(value) }, `${label}: ${value} MHz`)}>Review</button></div></div>)}</details>}
    {controls && <button className="button secondary" disabled={disabled} onClick={() => onChange({ kind: 'reset_all' }, 'Restore all supported graphics controls to driver defaults.')}>Restore driver defaults</button>}
    {!!device.unavailable_reasons.length && <details className="tuning-locks"><summary>Unavailable controls</summary><ul className="operation-steps">{device.unavailable_reasons.map(reason => <li key={reason}>{reason}</li>)}</ul></details>}
  </section>;
}
