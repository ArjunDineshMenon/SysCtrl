import { useEffect, useState } from 'react';
import { Download, Heart, ExternalLink, RefreshCw } from 'lucide-react';
import { command, desktop, errorMessage } from '../bridge';
import { disable, enable, isEnabled } from '@tauri-apps/plugin-autostart';
import { check } from '@tauri-apps/plugin-updater';
import type { Capabilities, Settings as AppSettings } from '../types';
import { download } from '../format';
import product from '../../public/product.json';
interface Props { settings: AppSettings; capabilities: Capabilities | null; onSaved: (s: AppSettings) => void; onMessage: (message: string) => void; refreshCapabilities: () => void }
export default function Settings({ settings, capabilities, onSaved, onMessage, refreshCapabilities }: Props) {
  const [draft, setDraft] = useState(settings); const [saving, setSaving] = useState(false); const [error, setError] = useState<string | null>(null);
  const [startup, setStartup] = useState(false); const [startupBusy, setStartupBusy] = useState(false);
  const [report, setReport] = useState<unknown>(null); const [reportBusy, setReportBusy] = useState(false); const [updating, setUpdating] = useState(false);
  useEffect(() => { setDraft(settings); }, [settings]);
  useEffect(() => { if (desktop) void isEnabled().then(setStartup).catch(e => setError(errorMessage(e))); }, []);
  useEffect(() => { const timer = setInterval(refreshCapabilities, 3000); return () => clearInterval(timer); }, [refreshCapabilities]);
  async function save() {
    setSaving(true); setError(null);
    try { await command('save_settings', { settings: draft }); onSaved(draft); refreshCapabilities(); onMessage('Settings saved'); }
    catch (e) { setError(errorMessage(e)); } finally { setSaving(false); }
  }
  async function toggleStartup() {
    setStartupBusy(true); try { if (startup) await disable(); else await enable(); setStartup(!startup); onMessage('Startup preference saved'); }
    catch (e) { setError(errorMessage(e)); } finally { setStartupBusy(false); }
  }
  async function previewReport() { setReportBusy(true); try { setReport(await command('get_diagnostic_report')); } catch (e) { setError(errorMessage(e)); } finally { setReportBusy(false); } }
  async function update() {
    setUpdating(true); try { const update = await check(); if (!update) onMessage('You have the latest version'); else if (window.confirm(`Install SysCtrl ${update.version}? Your settings will be preserved. The app will close after installation; reopen it to finish.`)) { await update.downloadAndInstall(); onMessage('Update installed. Quit and reopen SysCtrl to finish.'); } }
    catch (e) { setError(errorMessage(e)); } finally { setUpdating(false); }
  }
  const dirty = JSON.stringify(settings) !== JSON.stringify(draft);
  return <>
    {error && <div className="notice warning" role="alert">{error}</div>}
    {capabilities?.settings_warning && <div className="notice warning">{capabilities.settings_warning}</div>}
    <section className="panel settings-panel"><div className="panel-heading"><h2>Appearance & behavior</h2><span className="muted">Your preferences</span></div>
      <div className="setting-row"><div><label htmlFor="theme"><strong>Theme</strong></label><p>Choose an appearance that feels at home on your desktop.</p></div><select id="theme" value={draft.theme} onChange={e => setDraft({ ...draft, theme: e.target.value as AppSettings['theme'] })}><option value="system">System</option><option value="light">Light</option><option value="dark">Dark</option></select></div>
      <div className="setting-row"><div><label htmlFor="tray"><strong>Keep running when the window closes</strong></label><p>{capabilities?.tray_available ? 'Monitoring and alerts continue in the tray. Use Quit to stop.' : 'Requires an available desktop tray.'}</p></div><input id="tray" type="checkbox" disabled={!capabilities?.tray_available} checked={draft.close_to_tray} onChange={e => setDraft({ ...draft, close_to_tray: e.target.checked })} /></div>
      <div className="setting-row"><div><label htmlFor="startup"><strong>Open at login</strong></label><p>Start monitoring when you sign in. Off by default.</p></div><input id="startup" type="checkbox" disabled={!desktop || startupBusy} checked={startup} onChange={() => void toggleStartup()} /></div>
    </section>
    <section className="panel settings-panel"><div className="panel-heading"><h2>Prometheus exporter</h2><span className="badge neutral">Advanced</span></div>
      <div className="setting-row"><div><label htmlFor="metrics"><strong>Enable local metrics endpoint</strong></label><p>Read-only access on this computer, bound to 127.0.0.1.</p></div><input id="metrics" type="checkbox" checked={draft.metrics_enabled} onChange={e => setDraft({ ...draft, metrics_enabled: e.target.checked })} /></div>
      <div className="setting-row"><div><label htmlFor="port"><strong>Port</strong></label><p>Current status: {capabilities?.metrics_status || 'Unavailable'}</p></div><input id="port" type="number" min={1024} max={65535} value={draft.metrics_port} onChange={e => setDraft({ ...draft, metrics_port: Number(e.target.value) })} /></div>
    </section>
    <div className="save-row"><span className="muted">{dirty ? 'You have unsaved changes' : 'Preferences are saved locally'}</span><button className="button primary" disabled={saving || !dirty} onClick={() => void save()}>{saving ? 'Saving…' : 'Save settings'}</button></div>
    <section className="panel settings-panel"><div className="panel-heading"><h2>Updates & diagnostics</h2><span className="muted">Version 0.2.0</span></div>
      <div className="setting-row"><div><strong>Software updates</strong><p>{capabilities?.updates_configured ? 'Signed updates. You choose when to install.' : 'Automatic updates are unavailable in this preview. Check releases for new versions.'}</p></div>{capabilities?.updates_configured ? <button className="button secondary" disabled={!desktop || updating} onClick={() => void update()}><RefreshCw size={15} />{updating ? 'Checking…' : 'Check for updates'}</button> : <button className="button secondary" onClick={() => { void command('open_support', { destination: 'releases' }).catch(e => setError(errorMessage(e))); }}>View releases <ExternalLink size={14} /></button>}</div>
      <div className="setting-row"><div><strong>Diagnostic report</strong><p>Review a redacted report before exporting. No hostname, paths, process names, or hardware IDs.</p></div><button className="button secondary" disabled={reportBusy} onClick={() => void previewReport()}><Download size={15} />Preview report</button></div>
      {report !== null && <div className="diagnostic-preview"><pre>{JSON.stringify(report, null, 2)}</pre><button className="button secondary" onClick={() => { void download('sysctrl-diagnostics.json', JSON.stringify(report, null, 2)).catch(e => setError(errorMessage(e))); }}>Download reviewed report</button></div>}
    </section>
    <section className="panel support-panel"><div className="support-icon"><Heart size={22} /></div><div><h2>Help SysCtrl keep improving</h2><p>Core monitoring is free. Voluntary contributions help fund development and hardware testing.</p><span className="muted">{product.website_url ? 'Hosted checkout opens in your browser.' : 'Donations are coming later. Bug reports and feedback are welcome.'}</span></div><button className="button secondary" disabled={!product.website_url} onClick={() => { void command('open_support', { destination: 'donate' }).catch(e => setError(errorMessage(e))); }}>Support SysCtrl <ExternalLink size={14} /></button></section>
    <p className="settings-bottom">MIT licensed · Offline monitoring · <button className="text-button" onClick={() => { void command('open_support', { destination: 'support' }).catch(e => setError(errorMessage(e))); }}>Report an issue</button></p>
  </>;
}
