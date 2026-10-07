import { lazy, Suspense } from 'react';
import type { ActivityTab } from '../App';
import type { HistoryStore } from '../history';
import type { Settings, Snapshot } from '../types';
const Processes = lazy(() => import('./Processes'));
const History = lazy(() => import('./History'));
const Alerts = lazy(() => import('./Alerts'));
interface Props { tab: ActivityTab; onTab: (tab: ActivityTab) => void; snapshot: Snapshot | null; history: HistoryStore; settings: Settings; onSaved: (settings: Settings) => void; onMessage: (message: string) => void }
export default function Activity({ tab, onTab, snapshot, history, settings, onSaved, onMessage }: Props) {
  return <>
    <div className="section-tabs" role="group" aria-label="Activity sections">{([['apps', 'Apps'], ['history', 'History'], ['alerts', 'Alerts']] as const).map(([id, label]) => <button key={id} aria-pressed={tab === id} className={tab === id ? 'selected' : ''} onClick={() => onTab(id)}>{label}</button>)}</div>
    <Suspense fallback={<div className="panel empty-state" role="status">Loading activity…</div>}>
      {tab === 'apps' && <Processes />}
      {tab === 'history' && <History snapshot={snapshot} history={history} />}
      {tab === 'alerts' && <Alerts settings={settings} onSaved={onSaved} onMessage={onMessage} />}
    </Suspense>
  </>;
}
