'use client';

import { useEffect, useState } from 'react';
import { Bell } from 'lucide-react';
import { command, errorMessage } from '../lib/bridge';
import type { AlertEvent, Settings } from '@sysctrl/shared/types';
export default function Alerts({ settings, onSaved, onMessage }: { settings: Settings; onSaved: (s: Settings) => void; onMessage: (s: string) => void }) {
  const [thresholds, setThresholds] = useState(settings.alerts); const [history, setHistory] = useState<AlertEvent[]>([]); const [error, setError] = useState<string | null>(null); const [saving, setSaving] = useState(false);
  useEffect(() => { setThresholds(settings.alerts); }, [settings.alerts]);
  useEffect(() => {
    let active = true; const poll = () => { if (document.hidden) return; void command<AlertEvent[]>('get_alert_history').then(list => { if (active) setHistory(list); }).catch(e => { if (active) setError(errorMessage(e)); }); };
    poll(); const timer = setInterval(poll, 5000); return () => { active = false; clearInterval(timer); };
  }, []);
  async function save() { setSaving(true); setError(null); const next = { ...settings, alerts: thresholds };
    try { await command('save_settings', { settings: next }); onSaved(next); onMessage('Alert preferences saved'); } catch (e) { setError(errorMessage(e)); } finally { setSaving(false); } }
  return <>
    {error && <div className="notice warning" role="alert">{error}</div>}
    <section className="panel settings-panel"><div className="panel-heading"><h2><Bell size={18} />Desktop notifications</h2><span className="muted">Persistent preferences</span></div>
      <div className="setting-row"><div><label htmlFor="alerts-enabled"><strong>Enable alerts</strong></label><p>Notify when a reading stays above your threshold for five seconds.</p></div><input id="alerts-enabled" type="checkbox" checked={thresholds.enabled} onChange={e => setThresholds({ ...thresholds, enabled: e.target.checked })} /></div>
      {([{ key: 'cpu_temp_celsius', label: 'CPU temperature', unit: '°C', min: 30, max: 120 }, { key: 'gpu_temp_celsius', label: 'GPU temperature', unit: '°C', min: 30, max: 120 }, { key: 'disk_percent_full', label: 'Disk usage', unit: '%', min: 1, max: 100 }] as const).map(field => <div className="setting-row" key={field.key}><label htmlFor={field.key}><strong>{field.label}</strong></label><div className="input-unit"><input id={field.key} type="number" min={field.min} max={field.max} value={thresholds[field.key]} onChange={e => setThresholds({ ...thresholds, [field.key]: Number(e.target.value) })} /><span>{field.unit}</span></div></div>)}
      <p className="panel-note">Alerts reset below the threshold with a small margin and have a five-minute cooldown. Unavailable sensors cannot trigger alerts. Your operating system controls notification delivery. Demo mode sends no notifications.</p>
      <div className="save-row"><span className="muted">Defaults are starting points; safe temperatures vary by hardware.</span><button className="button primary" disabled={saving || JSON.stringify(thresholds) === JSON.stringify(settings.alerts)} onClick={() => void save()}>{saving ? 'Saving…' : 'Save alerts'}</button></div>
    </section>
    <section className="panel"><div className="panel-heading"><h2>Recent alerts</h2><span className="muted">This session · latest 100</span></div>{history.length ? history.map((event, i) => <div className="alert-row" key={`${event.timestamp_ms}:${i}`}><Bell size={17} /><div><strong>{event.title}</strong><p>{event.message}</p></div><time>{new Date(event.timestamp_ms).toLocaleTimeString()}</time></div>) : <div className="empty-state"><Bell size={24} /><h3>No alerts this session</h3><p>Threshold events appear here when monitoring detects them.</p></div>}</section>
  </>;
}
