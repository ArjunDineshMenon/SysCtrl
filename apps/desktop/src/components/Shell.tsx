'use client';

import { Component, useCallback, useEffect, useState, type ReactNode } from 'react';
import dynamic from 'next/dynamic';
import { Activity as ActivityIcon, House, HardDrive, SlidersHorizontal, Settings as SettingsIcon, Heart, ChevronRight, CircleHelp } from 'lucide-react';
import { defaultSettings, type Settings, type Capabilities, type Specs } from '@sysctrl/shared/types';
import { command, demo, errorMessage } from '../lib/bridge';
import { useMonitor } from '../lib/useMonitor';
import Overview from './Overview';

const Activity = dynamic(() => import('./Activity'), { ssr: false, loading: () => <div className="panel empty-state" role="status">Opening activity…</div> });
const Storage = dynamic(() => import('./Storage'), { ssr: false, loading: () => <div className="panel empty-state" role="status">Opening storage…</div> });
const Tuning = dynamic(() => import('./Tuning'), { ssr: false, loading: () => <div className="panel empty-state" role="status">Opening tuning pro…</div> });
const Support = dynamic(() => import('./Support'), { ssr: false, loading: () => <div className="panel empty-state" role="status">Opening support sysctrl…</div> });
const SettingsPanel = dynamic(() => import('./Settings'), { ssr: false, loading: () => <div className="panel empty-state" role="status">Opening settings…</div> });

const navigation = [
  { id: 'home', label: 'Home', icon: House, title: 'Your computer, at a glance.', subtitle: 'A little clarity for your everyday computing.' },
  { id: 'activity', label: 'Activity', icon: ActivityIcon, title: 'See what’s happening.', subtitle: 'Running apps, performance history, and useful alerts.' },
  { id: 'storage', label: 'Storage', icon: HardDrive, title: 'Make room for what matters.', subtitle: 'Understand your space and manage supported data partitions.' },
  { id: 'tuning', label: 'Tuning Pro', icon: SlidersHorizontal, title: 'Find your balance.', subtitle: 'Power, clocks, voltage, and profiles — where your hardware supports them.' },
  { id: 'settings', label: 'Settings', icon: SettingsIcon, title: 'Make yourself at home.', subtitle: 'Appearance, background monitoring, and updates.' },
  { id: 'support', label: 'Support SysCtrl', icon: Heart, title: 'Help SysCtrl grow.', subtitle: 'Free monitoring, supported by people who find it useful.' },
] as const;

type Page = typeof navigation[number]['id'];
export type ActivityTab = 'apps' | 'history' | 'alerts';

class ErrorBoundary extends Component<{ children: ReactNode }, { error: boolean }> {
  state = { error: false };
  static getDerivedStateFromError() { return { error: true }; }
  render() {
    return this.state.error
      ? <main className="fatal"><h1>SysCtrl couldn’t display this page.</h1><p>Your hardware remains managed by your operating system.</p><button className="button primary" onClick={() => location.reload()}>Reload interface</button></main>
      : this.props.children;
  }
}

function ShellInner({ version }: { version: string }) {
  const [page, setPage] = useState<Page>('home');
  const [activityTab, setActivityTab] = useState<ActivityTab>('apps');
  const [diskBusy, setDiskBusy] = useState(false);
  const [tuningBusy, setTuningBusy] = useState(false);
  const [settings, setSettings] = useState<Settings>(defaultSettings);
  const [capabilities, setCapabilities] = useState<Capabilities | null>(null);
  const [specs, setSpecs] = useState<Specs | null>(null);
  const [specError, setSpecError] = useState<string | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const { snapshot, error, history } = useMonitor();
  const nav = navigation.find(n => n.id === page)!;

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
    const media = matchMedia('(prefers-color-scheme: dark)');
    const apply = () => { document.documentElement.dataset.theme = settings.theme === 'system' ? media.matches ? 'dark' : 'light' : settings.theme; };
    apply();
    media.addEventListener('change', apply);
    return () => media.removeEventListener('change', apply);
  }, [settings.theme]);

  useEffect(() => { if (message) { const timer = setTimeout(() => setMessage(null), 6000); return () => clearTimeout(timer); } }, [message]);
  useEffect(() => { document.title = `${nav.label} · SysCtrl`; }, [nav.label]);
  useEffect(() => { window.scrollTo({ top: 0 }); }, [page]);

  const preview = demo || snapshot?.demo;
  const warnings = snapshot?.collectors.filter(c => c.status === 'stale' || c.status === 'unavailable') ?? [];
  const openHistory = () => { setActivityTab('history'); setPage('activity'); };

  return (
    <div className="app-shell">
      <a href="#main-content" className="skip-link">Skip to content</a>
      <aside className="sidebar">
        <a href="#home" className="brand" aria-label="SysCtrl home" aria-disabled={diskBusy || tuningBusy} onClick={e => { e.preventDefault(); if (!diskBusy && !tuningBusy) setPage('home'); }}>
          <img className="brand-mark" src="/favicon.svg" width="36" height="36" alt="" />
          <span>SysCtrl<small>A clearer view</small></span>
        </a>
        <span className="nav-label">YOUR COMPUTER</span>
        <nav aria-label="Main navigation">
          {navigation.map(n => (
            <button
              key={n.id}
              disabled={(diskBusy && n.id !== 'storage') || (tuningBusy && n.id !== 'tuning')}
              aria-label={n.label}
              title={n.label}
              className={`nav-item ${n.id === 'support' ? 'support-nav' : ''} ${page === n.id ? 'active' : ''}`}
              aria-current={page === n.id ? 'page' : undefined}
              onClick={() => setPage(n.id)}
            >
              <n.icon size={18} />
              <span>{n.label}</span>
              {page === n.id && <span className="nav-indicator" />}
            </button>
          ))}
        </nav>
        <div className="sidebar-bottom">
          <div className="sidebar-version"><span className="tiny-dot" />On your device<span>v{version}</span></div>
        </div>
      </aside>
      <div className="main-shell">
        <header className="topbar">
          <div><span className="muted">Your computer</span><ChevronRight size={13} /><strong>{nav.label}</strong></div>
          <div className="topbar-right">
            <span className={`live-status ${!snapshot || error ? 'offline' : ''}`}>
              <span className="tiny-dot" />{preview ? 'Demo preview' : snapshot && !error ? 'Live readings' : 'Waiting for readings'}
            </span>
            <button className="icon-button" aria-label="Report an issue" onClick={() => { void command('open_support', { destination: 'support' }).catch(e => setMessage(errorMessage(e))); }}>
              <CircleHelp size={19} />
            </button>
          </div>
        </header>
        <main id="main-content" tabIndex={-1} className="main-content">
          <div className="page-heading"><div><h1>{nav.title}</h1><p>{nav.subtitle}</p></div></div>
          {preview && <div className="notice demo" role="status"><strong>Demo mode</strong> Synthetic sample data for interface preview. These are not readings from your computer.</div>}
          {capabilities?.experimental && <div className="notice warning">{capabilities.platform} support is in preview. Some readings depend on your hardware and driver.</div>}
          {error && <div className="notice warning" role="alert">{error}</div>}
          {warnings.length > 0 && (
            <details className="sensor-notice">
              <summary>{warnings.length} sensor group{warnings.length === 1 ? '' : 's'} temporarily unavailable</summary>
              <p>Other readings continue updating.</p>
              {warnings.map(w => <p key={w.id}>{w.id.startsWith('gpu:') ? 'Graphics' : w.id} · {w.message}</p>)}
            </details>
          )}
          {page === 'home' && <Overview snapshot={snapshot} specs={specs} history={history} onHistory={openHistory} onStorage={() => setPage('storage')} specError={specError} onRetrySpecs={fetchSpecs} />}
          {page === 'activity' && <Activity tab={activityTab} onTab={setActivityTab} snapshot={snapshot} history={history} settings={settings} onSaved={setSettings} onMessage={setMessage} />}
          {page === 'storage' && <Storage snapshot={snapshot} history={history} onDiskBusy={setDiskBusy} />}
          {page === 'tuning' && <Tuning snapshot={snapshot} capabilities={capabilities} onBusy={setTuningBusy} />}
          {page === 'support' && <Support onMessage={setMessage} />}
          {page === 'settings' && <SettingsPanel settings={settings} capabilities={capabilities} onSaved={setSettings} onMessage={setMessage} refreshCapabilities={refreshCapabilities} />}
          <footer className="app-footer">
            <span>SysCtrl · Your data stays on this device</span>
            <span>{snapshot ? `Last reading ${new Date(snapshot.timestamp_ms).toLocaleTimeString()}` : 'No readings received'}</span>
          </footer>
        </main>
      </div>
      {message && <div className="toast" role="status">{message}<button className="icon-button" onClick={() => setMessage(null)} aria-label="Dismiss message">×</button></div>}
    </div>
  );
}

export default function Shell({ version }: { version: string }) {
  return <ErrorBoundary><ShellInner version={version} /></ErrorBoundary>;
}
