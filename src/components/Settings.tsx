import LegacyRestore from './LegacyRestore';
import { memo, useEffect, useState } from 'react';
import { Download, ExternalLink, RefreshCw } from 'lucide-react';
import { command, desktop, errorMessage } from '../bridge';
import { disable, enable, isEnabled } from '@tauri-apps/plugin-autostart';
import { check } from '@tauri-apps/plugin-updater';
import type { Capabilities, Settings as AppSettings } from '../types';
import { download } from '../format';
import { version } from '../../package.json';
interface Props { onBusy: (busy: boolean) => void; settings: AppSettings; capabilities: Capabilities | null; onSaved: (s: AppSettings) => void; onMessage: (message: string) => void; refreshCapabilities: () => void }
function Settings({ onBusy, settings, capabilities, onSaved, onMessage, refreshCapabilities }: Props) {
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
      <div className="setting-row"><div><label htmlFor="startup"><strong>Open at login</strong></label><p>{capabilities?.administrator_required ? 'Windows requires administrator consent when SysCtrl opens. Automatic login startup is unavailable.' : 'Start monitoring when you sign in. Off by default.'}</p></div><input id="startup" type="checkbox" disabled={!desktop || startupBusy || capabilities?.administrator_required} checked={startup && !capabilities?.administrator_required} onChange={() => void toggleStartup()} /></div>
    </section>
    <details className="panel settings-panel disclosure"><summary><span>Advanced settings</span><span className="muted">Local metrics</span></summary><div className="disclosure-content"><div className="panel-heading"><h2>Prometheus exporter</h2></div>
      <div className="setting-row"><div><label htmlFor="metrics"><strong>Enable local metrics endpoint</strong></label><p>Read-only access on this computer, bound to 127.0.0.1.</p></div><input id="metrics" type="checkbox" checked={draft.metrics_enabled} onChange={e => setDraft({ ...draft, metrics_enabled: e.target.checked })} /></div>
      <div className="setting-row"><div><label htmlFor="port"><strong>Port</strong></label><p>Current status: {capabilities?.metrics_status || 'Unavailable'}</p></div><input id="port" type="number" min={1024} max={65535} value={draft.metrics_port} onChange={e => setDraft({ ...draft, metrics_port: Number(e.target.value) })} /></div>
    </div></details>
    <div className="save-row"><span className="muted">{dirty ? 'You have unsaved changes' : 'Preferences are saved locally'}</span><button className="button primary" disabled={saving || !dirty} onClick={() => void save()}>{saving ? 'Saving…' : 'Save settings'}</button></div>
    <section className="panel settings-panel"><div className="panel-heading"><h2>Updates & diagnostics</h2><span className="muted">Version {version}</span></div>
      <div className="setting-row"><div><strong>Software updates</strong><p>{capabilities?.updates_configured ? 'Signed updates. You choose when to install.' : 'Automatic updates are unavailable in this preview. Visit the website for new versions.'}</p></div>{capabilities?.updates_configured ? <button className="button secondary" disabled={!desktop || updating} onClick={() => void update()}><RefreshCw size={15} />{updating ? 'Checking…' : 'Check for updates'}</button> : <button className="button secondary" onClick={() => { void command('open_support', { destination: 'releases' }).catch(e => setError(errorMessage(e))); }}>What’s new <ExternalLink size={14} /></button>}</div>
      <div className="setting-row"><div><strong>Diagnostic report</strong><p>Review a redacted report before exporting. No hostname, paths, process names, or hardware IDs.</p></div><button className="button secondary" disabled={reportBusy} onClick={() => void previewReport()}><Download size={15} />Preview report</button></div>
      {report !== null && <div className="diagnostic-preview"><pre>{JSON.stringify(report, null, 2)}</pre><button className="button secondary" onClick={() => { void download('sysctrl-diagnostics.json', JSON.stringify(report, null, 2)).catch(e => setError(errorMessage(e))); }}>Download reviewed report</button></div>}
    </section>
    <LegacyRestore capabilities={capabilities} onBusy={onBusy} />
    <p className="settings-bottom">Offline monitoring · <button className="text-button" onClick={() => { void command('open_support', { destination: 'support' }).catch(e => setError(errorMessage(e))); }}>Help & feedback</button></p>
  </>;
}

export default memo(Settings);
