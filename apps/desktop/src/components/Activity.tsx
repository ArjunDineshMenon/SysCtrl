'use client';

import dynamic from 'next/dynamic';
import type { ActivityTab } from './Shell';
import type { HistoryStore } from '../lib/history';
import type { Settings, Snapshot } from '@sysctrl/shared/types';
const Processes = dynamic(() => import('./Processes'), { ssr: false, loading: () => <div className="panel empty-state" role="status">Loading activity…</div> });
const History = dynamic(() => import('./History'), { ssr: false, loading: () => <div className="panel empty-state" role="status">Loading activity…</div> });
const Alerts = dynamic(() => import('./Alerts'), { ssr: false, loading: () => <div className="panel empty-state" role="status">Loading activity…</div> });
interface Props { tab: ActivityTab; onTab: (tab: ActivityTab) => void; snapshot: Snapshot | null; history: HistoryStore; settings: Settings; onSaved: (settings: Settings) => void; onMessage: (message: string) => void }
export default function Activity({ tab, onTab, snapshot, history, settings, onSaved, onMessage }: Props) {
  return <>
    <div className="section-tabs" role="group" aria-label="Activity sections">{([['apps', 'Apps'], ['history', 'History'], ['alerts', 'Alerts']] as const).map(([id, label]) => <button key={id} aria-pressed={tab === id} className={tab === id ? 'selected' : ''} onClick={() => onTab(id)}>{label}</button>)}</div>
    {tab === 'apps' && <Processes />}
    {tab === 'history' && <History snapshot={snapshot} history={history} />}
    {tab === 'alerts' && <Alerts settings={settings} onSaved={onSaved} onMessage={onMessage} />}
  </>;
}
