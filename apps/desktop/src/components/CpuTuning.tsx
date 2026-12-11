'use client';

import { useCallback, useEffect, useRef, useState } from 'react';
import { RefreshCw } from 'lucide-react';
import { command, demo, errorMessage } from '../lib/bridge';
import { number } from '../lib/format';
import { cpuCapReason } from '../lib/tuningReasons';
import type { Capabilities, CpuAction, CpuPolicy, CpuTuningResult, CpuTuningStatus, Snapshot } from '@sysctrl/shared/types';

export default function CpuTuning({ capabilities, snapshot, blockedByOther, onBusy }: { capabilities: Capabilities | null; snapshot: Snapshot | null; blockedByOther: boolean; onBusy: (busy: boolean) => void }) {
  const [status, setStatus] = useState<CpuTuningStatus | null>(null);
  const [loading, setLoading] = useState(true); const [busy, setBusy] = useState(false);
  const [ac, setAc] = useState('0'); const [dc, setDc] = useState('0');
  const [error, setError] = useState<string | null>(null); const [result, setResult] = useState<CpuTuningResult | null>(null);
  const [pending, setPending] = useState<{ action: CpuAction; expected: CpuPolicy } | null>(null);
  const [acknowledged, setAcknowledged] = useState(false);
  const dialog = useRef<HTMLDialogElement>(null); const cancel = useRef<HTMLButtonElement>(null); const opener = useRef<HTMLElement | null>(null);
  useEffect(() => { onBusy(busy); return () => onBusy(false); }, [busy, onBusy]);
  const refresh = useCallback(async () => {
    setLoading(true); setError(null);
    try {
      const next = await command<CpuTuningStatus>('get_cpu_tuning_status'); setStatus(next);
      setAc(String(next.policy?.groups[0]?.ac_mhz ?? 0)); setDc(String(next.policy?.groups[0]?.dc_mhz ?? 0));
    } catch (e) { setError(errorMessage(e)); } finally { setLoading(false); }
  }, []);
  useEffect(() => { void refresh(); }, [refresh]);
  useEffect(() => {
    if (!pending) return;
    const element = dialog.current; element?.showModal(); cancel.current?.focus();
    return () => { element?.close(); opener.current?.focus(); };
  }, [pending]);
  const blocked = demo ? 'The interface preview cannot change hardware.' : busy || blockedByOther ? 'A hardware operation is in progress.' : loading ? 'Checking CPU power settings.' : !status?.frequency_cap.available ? status?.frequency_cap.reason ?? 'CPU frequency control is unavailable.' : !capabilities?.administrator ? 'Reopen SysCtrl as administrator to change CPU settings.' : null;
  const policy = status?.policy;
  const unchanged = !!policy && policy.groups.every(g => g.ac_mhz === Number(ac) && g.dc_mhz === Number(dc));
  const reason = blocked ?? cpuCapReason(ac) ?? cpuCapReason(dc) ?? (unchanged ? 'The selected values are unchanged.' : null);
  const restoreReason = blocked ?? (!status?.can_restore ? status?.restore_reason ?? 'No original policy is saved.' : null);
  function review(action: CpuAction) {
    if (!policy) return; opener.current = document.activeElement as HTMLElement; setAcknowledged(false); setPending({ action, expected: policy });
  }
  async function apply() {
    if (!pending || !acknowledged) return; setBusy(true); setError(null); setResult(null);
    try { setResult(await command<CpuTuningResult>('apply_cpu_tuning', { request: { ...pending, acknowledge_risk: true } })); setPending(null); await refresh(); }
    catch (e) { setPending(null); await refresh(); setError(errorMessage(e)); }
    finally { setBusy(false); }
  }
  return <section className="panel" aria-labelledby="cpu-tuning-title">
    <div className="panel-heading"><h2 id="cpu-tuning-title">Processor</h2><button className="button secondary" disabled={loading || busy || blockedByOther} onClick={() => void refresh()}><RefreshCw size={15} />Refresh processor</button></div>
    <p>{status?.cpu_name ?? 'Checking processor…'}</p>
    <p className="panel-note">Physical tuning validation: {status?.physical_validation === 'validated' ? 'recorded for this configuration' : 'not performed on this configuration'}.</p>
    {error && <p className="notice warning" role="alert">{error}</p>}
    <div className="setting-row"><div><h3>Overclocking</h3><p>{status?.overclocking.reason ?? 'Checking vendor integration.'}</p></div><span className="badge neutral">Unavailable</span></div>
    <div className="setting-row"><div><h3>Undervolting</h3><p>{status?.undervolting.reason ?? 'Checking vendor integration.'}</p></div><span className="badge neutral">Unavailable</span></div>
    <h3>CPU frequency cap</h3><p className="muted">Limit Windows’ requested maximum frequency. 0 removes the cap. This cannot overclock your processor; actual clocks depend on its firmware and workload.</p>
    <p className="panel-note">{status?.frequency_cap.evidence}</p>
    {policy && <><p className="panel-note">Active plan: {policy.scheme_id}. All reported processor classes are included.</p><div className="tuning-platforms">{(['ac', 'dc'] as const).map(mode => {
      const value = mode === 'ac' ? ac : dc; const change = mode === 'ac' ? setAc : setDc;
      return <div key={mode}><label htmlFor={`cpu-${mode}`}><strong>{mode === 'ac' ? 'Plugged in cap' : 'Battery cap'} (MHz)</strong></label><input aria-label={`${mode === 'ac' ? 'Plugged in' : 'Battery'} frequency cap slider`} type="range" min={0} max={64000} step={100} value={Math.min(64000, Math.max(0, Number(value) || 0))} disabled={!!blocked} onChange={e => change(e.target.value)} /><input id={`cpu-${mode}`} type="number" min={0} max={64000} step={1} value={value} disabled={!!blocked} onChange={e => change(e.target.value)} /><p className="panel-note">Current policy: {policy.groups.map(g => `${g[`${mode}_mhz`]} MHz`).join(' / ')}.</p></div>;
    })}</div></>}
    <button className="button primary" disabled={!!reason || !policy} aria-describedby="cpu-review-reason" onClick={() => review({ kind: 'frequency_cap', ac_mhz: Number(ac), dc_mhz: Number(dc) })}>Review CPU cap</button>
    <p id="cpu-review-reason" className="panel-note" role="status">{reason ?? 'Ready to review. No settings have been changed.'}</p>
    <button className="button secondary" disabled={!!restoreReason || !policy} aria-describedby="cpu-restore-reason" onClick={() => review({ kind: 'restore' })}>Restore original CPU policy</button><p id="cpu-restore-reason" className="panel-note">{restoreReason ?? 'Restore the AC/DC values saved before SysCtrl’s first change to this plan.'}</p>
    <dl className="details"><div><dt>OS-reported clock</dt><dd>{number(snapshot?.cpu.freq_mhz, ' MHz')}</dd></div><div><dt>Temperature</dt><dd>{number(snapshot?.cpu.temp_celsius, '°C')}</dd></div></dl>
    <p className="panel-note">Live readings are separate from policy readback. A matching setting is not proof of a sustained frequency limit or stability. Power policy changes persist in Windows; SysCtrl does not apply profiles at startup.</p>
    {result && <div role="status" className={result.verified ? 'notice' : 'notice warning'}><strong>{result.verified ? 'Policy setting verified' : 'Policy setting not verified'}</strong><p>{result.message}</p><p>Requested: {result.requested.groups.map(g => `AC ${g.ac_mhz} / battery ${g.dc_mhz} MHz`).join('; ')}. Readback: {result.readback?.groups.map(g => `AC ${g.ac_mhz} / battery ${g.dc_mhz} MHz`).join('; ') ?? 'unavailable'}.</p></div>}
    {pending && <dialog ref={dialog} className="confirm-dialog" aria-labelledby="cpu-confirm-title" onCancel={e => { if (busy) e.preventDefault(); else setPending(null); }}><h2 id="cpu-confirm-title">Apply CPU power policy?</h2><p>{pending.action.kind === 'restore' ? 'Restore the saved original settings for this power plan.' : `Plugged in: ${pending.action.ac_mhz} MHz. Battery: ${pending.action.dc_mhz} MHz. 0 means no cap.`}</p><p>Windows saves this setting. Actual frequency behavior is not yet physically validated.</p><label className="acknowledgement"><input type="checkbox" checked={acknowledged} disabled={busy} onChange={e => setAcknowledged(e.target.checked)} /><span>I reviewed the power policy and understand this can change performance.</span></label><div><button ref={cancel} className="button secondary" disabled={busy} onClick={() => setPending(null)}>Cancel</button><button className="button primary" disabled={busy || !acknowledged} onClick={() => void apply()}>{busy ? 'Applying…' : 'Apply CPU policy'}</button></div></dialog>}
  </section>;
}
