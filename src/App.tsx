import { Component, useCallback, useEffect, useState, type ReactNode } from 'react';
import { Activity, LayoutDashboard, ListFilter, Cpu, ChartNoAxesCombined, Bell, Settings as SettingsIcon, Heart, ChevronRight, CircleHelp, ShieldCheck } from 'lucide-react';
import { command, demo, errorMessage } from './bridge';
import { useMonitor } from './useMonitor';
import { defaultSettings, type Settings, type Capabilities, type Specs } from './types';
import Overview from './components/Overview';
import Processes from './components/Processes';
import Hardware from './components/Hardware';
import History from './components/History';
import Alerts from './components/Alerts';
import SettingsPanel from './components/Settings';

const navigation = [
  { id: 'overview', label: 'Overview', icon: LayoutDashboard, title: 'Your computer, at a glance.', subtitle: 'A clear view of what’s happening on your system.' },
  { id: 'processes', label: 'Processes', icon: ListFilter, title: 'See what’s using your resources.', subtitle: 'Find running apps and compare their CPU and memory use.' },
  { id: 'hardware', label: 'Hardware', icon: Cpu, title: 'Get to know your hardware.', subtitle: 'Your system specifications, without digging through menus.' },
  { id: 'history', label: 'History', icon: ChartNoAxesCombined, title: 'Put performance in perspective.', subtitle: 'Follow changes over time and spot unusual patterns.' },
  { id: 'alerts', label: 'Alerts', icon: Bell, title: 'Stay informed, without the noise.', subtitle: 'Choose the thresholds that matter to you.' },
  { id: 'settings', label: 'Settings', icon: SettingsIcon, title: 'Make SysCtrl your own.', subtitle: 'Appearance, background monitoring, and useful extras.' },
] as const;
type Page = typeof navigation[number]['id'];
class ErrorBoundary extends Component<{ children: ReactNode }, { error: boolean }> {
  state = { error: false }; static getDerivedStateFromError() { return { error: true }; }
  render() { return this.state.error ? <main className="fatal"><h1>SysCtrl couldn’t display this page.</h1><p>Your hardware remains managed by your operating system.</p><button className="button primary" onClick={() => location.reload()}>Reload interface</button></main> : this.props.children; }
}
function Shell() {
  const [page, setPage] = useState<Page>('overview'); const [settings, setSettings] = useState<Settings>(defaultSettings);
  const [capabilities, setCapabilities] = useState<Capabilities | null>(null); const [specs, setSpecs] = useState<Specs | null>(null); const [specError, setSpecError] = useState<string | null>(null);
  const [message, setMessage] = useState<string | null>(null); const { snapshot, error, history } = useMonitor(); const nav = navigation.find(n => n.id === page)!;
  const refreshCapabilities = useCallback(() => { void command<Capabilities>('get_capabilities').then(setCapabilities).catch(() => {}); }, []);
  const fetchSpecs = useCallback(() => { setSpecError(null); void command<Specs>('get_system_specs').then(setSpecs).catch(e => setSpecError(errorMessage(e))); }, []);
  useEffect(() => {
    let active = true;
    void command<Settings>('get_settings').then(s => { if (active) setSettings(s); }).catch(e => { if (active) setMessage(errorMessage(e)); });
    void command<Capabilities>('get_capabilities').then(c => { if (active) setCapabilities(c); }).catch(() => {});
    void command<Specs>('get_system_specs').then(h => { if (active) setSpecs(h); }).catch(e => { if (active) setSpecError(errorMessage(e)); });
    return () => { active = false; };
  }, []);
  useEffect(() => {
    const media = matchMedia('(prefers-color-scheme: dark)'); const apply = () => { document.documentElement.dataset.theme = settings.theme === 'system' ? media.matches ? 'dark' : 'light' : settings.theme; };
    apply(); media.addEventListener('change', apply); return () => media.removeEventListener('change', apply);
  }, [settings.theme]);
  useEffect(() => { if (message) { const timer = setTimeout(() => setMessage(null), 6000); return () => clearTimeout(timer); } }, [message]);
  useEffect(() => { document.title = `${nav.label} · SysCtrl`; }, [nav.label]);
  useEffect(() => { window.scrollTo({ top: 0 }); }, [page]);
  const preview = demo || snapshot?.demo; const warnings = snapshot?.collectors.filter(c => c.status === 'stale' || c.status === 'unavailable') ?? [];
  return <div className="app-shell">
    <a href="#main-content" className="skip-link">Skip to content</a>
    <aside className="sidebar"><a href="#overview" className="brand" aria-label="SysCtrl overview" onClick={e => { e.preventDefault(); setPage('overview'); }}><span className="brand-mark"><Activity size={22} /></span><span>SysCtrl<small>Understand your system</small></span></a>
      <span className="nav-label">WORKSPACE</span><nav aria-label="Main navigation">{navigation.map(n => <button key={n.id} aria-label={n.label} className={`nav-item ${page === n.id ? 'active' : ''}`} aria-current={page === n.id ? 'page' : undefined} onClick={() => setPage(n.id)}><n.icon size={18} /><span>{n.label}</span>{page === n.id && <span className="nav-indicator" />}</button>)}</nav>
      <div className="sidebar-bottom"><button className="support-nav" aria-label="Support SysCtrl" onClick={() => setPage('settings')}><Heart size={17} /><span>Support SysCtrl</span><ChevronRight size={14} /></button><div className="sidebar-version"><span className="tiny-dot" /> Local & private<span>v0.2.0</span></div></div>
    </aside>
    <div className="main-shell"><header className="topbar"><div><span className="muted">Workspace</span><ChevronRight size={13} /><strong>{nav.label}</strong></div><div className="topbar-right"><span className={`live-status ${!snapshot ? 'offline' : ''}`}><span className="tiny-dot" />{preview ? 'Demo preview' : snapshot && !error ? 'Monitoring live' : 'Waiting for telemetry'}</span><button className="icon-button" aria-label="Report an issue" onClick={() => { void command('open_support', { destination: 'support' }).catch(e => setMessage(errorMessage(e))); }}><CircleHelp size={19} /></button></div></header>
      <main id="main-content" tabIndex={-1} className="main-content"><div className="page-heading"><div><span className="eyebrow">{nav.label}</span><h1>{nav.title}</h1><p>{nav.subtitle}</p></div><span className="privacy-badge"><ShieldCheck size={15} />On this device</span></div>
        {preview && <div className="notice demo" role="status"><strong>Demo mode</strong> Synthetic sample data for interface preview. These are not readings from your computer.</div>}
        {capabilities?.experimental && <div className="notice warning">{capabilities.platform} support is experimental. Core monitoring is implemented; hardware validation is pending.</div>}
        {error && <div className="notice warning" role="alert">{error}</div>}
        {warnings.length > 0 && <div className="notice warning">{warnings.length} collector{warnings.length === 1 ? '' : 's'} unavailable or stale. Other readings continue updating.<details><summary>Show sensor details</summary>{warnings.map(w => <p key={w.id}>{w.id.startsWith('gpu:') ? 'GPU' : w.id} · {w.message}</p>)}</details></div>}
        {page === 'overview' && <Overview snapshot={snapshot} specs={specs} history={history} onHistory={() => setPage('history')} />}
        {page === 'processes' && <Processes />}
        {page === 'hardware' && <Hardware specs={specs} snapshot={snapshot} error={specError} onRetry={fetchSpecs} />}
        {page === 'history' && <History snapshot={snapshot} history={history} />}
        {page === 'alerts' && <Alerts settings={settings} onSaved={setSettings} onMessage={setMessage} />}
        {page === 'settings' && <SettingsPanel settings={settings} capabilities={capabilities} onSaved={setSettings} onMessage={setMessage} refreshCapabilities={refreshCapabilities} />}
        <footer className="app-footer"><span>SysCtrl · Built for a clearer view</span><span>{snapshot ? `Last sample ${new Date(snapshot.timestamp_ms).toLocaleTimeString()}` : 'No sample received'}</span></footer>
      </main>
    </div>
    {message && <div className="toast" role="status">{message}<button className="icon-button" onClick={() => setMessage(null)} aria-label="Dismiss message">×</button></div>}
  </div>;
}
export default function App() { return <ErrorBoundary><Shell /></ErrorBoundary>; }
