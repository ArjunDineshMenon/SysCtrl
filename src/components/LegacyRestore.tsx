import { useState } from 'react';
import { command, errorMessage } from '../bridge';
import type { Capabilities, CpuTuningStatus, CpuTuningResult, TuningStatus, TuningResult } from '../types';

export default function LegacyRestore({ capabilities, onBusy }: { capabilities: Capabilities | null; onBusy: (busy: boolean) => void }) {
  const [cpu, setCpu] = useState<CpuTuningStatus | null>(null);
  const [gpu, setGpu] = useState<TuningStatus | null>(null);
  const [device, setDevice] = useState('');
  const [busy, setBusy] = useState(false);
  const [confirmation, setConfirmation] = useState<'cpu' | 'gpu' | null>(null);
  const [acknowledged, setAcknowledged] = useState(false);
  const [terms, setTerms] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [result, setResult] = useState<CpuTuningResult | TuningResult | null>(null);
  const permitted = capabilities?.administrator === true;
  const amd = device.startsWith('AMD-');
  function lock(value: boolean) { setBusy(value); onBusy(value); }
  async function scan() {
    lock(true); setError(null); setResult(null); setConfirmation(null);
    const results = await Promise.allSettled([command<CpuTuningStatus>('get_cpu_tuning_status'), command<TuningStatus>('get_tuning_status')]);
    setCpu(results[0].status === 'fulfilled' ? results[0].value : null);
    setGpu(results[1].status === 'fulfilled' ? results[1].value : null);
    setDevice(results[1].status === 'fulfilled' ? results[1].value.devices[0]?.device_id ?? '' : '');
    setError(results.filter(r => r.status === 'rejected').map(r => errorMessage(r.reason)).join(' ') || null);
    lock(false);
  }
  function review(kind: 'cpu' | 'gpu') { setConfirmation(kind); setAcknowledged(false); setTerms(false); setResult(null); setError(null); }
  async function restore() {
    if (!permitted || busy || !acknowledged || !confirmation || (confirmation === 'gpu' && amd && !terms)) return;
    lock(true); setError(null);
    try {
      const outcome = confirmation === 'cpu'
        ? await command<CpuTuningResult>('restore_cpu_policy', { request: { expected: cpu!.policy, acknowledge_risk: true } })
        : await command<TuningResult>('restore_gpu_defaults', { request: { device_id: device, acknowledge_risk: true, acknowledge_amd_terms: terms } });
      setResult(outcome); setConfirmation(null); setCpu(null); setGpu(null);
    } catch (e) { setError(errorMessage(e)); setConfirmation(null); setCpu(null); setGpu(null); }
    finally { lock(false); }
  }
  return <details className="panel settings-panel disclosure"><summary>Restore settings from earlier versions</summary><div className="disclosure-content">
    <p>Tuning has been removed. Use these controls only to restore settings changed with an earlier version of SysCtrl. Nothing is applied automatically.</p>
    <button className="button secondary" disabled={busy} onClick={() => void scan()}>{busy ? 'Working…' : 'Check restoration options'}</button>
    {!permitted && <p className="notice warning">Administrator access is required to restore hardware settings.</p>}
    {error && <p role="alert" className="notice warning">{error} Check restoration options again before retrying.</p>}
    {cpu && <div className="setting-row"><div><strong>Saved CPU power policy</strong><p>{cpu.can_restore ? 'Restore the original plugged-in and battery frequency limits saved by SysCtrl.' : cpu.restore_reason || 'No saved CPU policy is available.'}</p></div><button className="button secondary" disabled={busy || !permitted || !cpu.can_restore || !cpu.policy} onClick={() => review('cpu')}>Review CPU restoration</button></div>}
    {gpu && <div className="setting-row"><div><strong>GPU driver defaults</strong><p>This resets supported power, clock and voltage settings, including legacy memory offsets. It can replace changes made by other utilities. SysCtrl has no saved original GPU configuration.</p>{gpu.devices.length === 0 && <p>{gpu.message || 'No supported GPU restoration interface is available.'}</p>}{gpu.devices.length > 0 && <label>Graphics device<select aria-label="Restoration graphics device" value={device} disabled={busy || confirmation !== null} onChange={e => setDevice(e.target.value)}>{gpu.devices.map(d => <option value={d.device_id} key={d.device_id}>{d.name}</option>)}</select></label>}</div><button className="button secondary" disabled={busy || !permitted || !device} onClick={() => review('gpu')}>Review GPU defaults</button></div>}
    {confirmation && <section aria-label="Confirm legacy restoration" className="notice warning"><h3>{confirmation === 'cpu' ? 'Restore saved CPU policy' : 'Reset GPU to driver defaults'}</h3><p>A reset may only partially succeed. Readback and individual failures will be shown. These controls have not received dedicated physical hardware validation.</p><label><input type="checkbox" disabled={busy} checked={acknowledged} onChange={e => setAcknowledged(e.target.checked)} /> I understand and want to restore these settings</label>{confirmation === 'gpu' && amd && <label><input type="checkbox" disabled={busy} checked={terms} onChange={e => setTerms(e.target.checked)} /> I accept the AMD component terms included with SysCtrl</label>}<div className="disk-operation-actions"><button className="button secondary" disabled={busy} onClick={() => setConfirmation(null)}>Cancel restoration</button><button className="button primary" disabled={busy || !permitted || !acknowledged || (confirmation === 'gpu' && amd && !terms)} onClick={() => void restore()}>Confirm restoration</button></div></section>}
    {result && <div role="status" className="notice"><strong>{result.verified ? 'Restoration readback verified' : 'Restoration is not fully verified'}</strong><p>{result.message}</p>{'steps' in result && <ul>{result.steps.map((step, i) => <li key={i}>{step.success ? 'Accepted' : 'Failed'}: {step.action} — {step.message}</li>)}</ul>}<p>Setting readback does not establish measured hardware behavior or stability.</p></div>}
  </div></details>;
}
