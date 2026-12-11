'use client';

import { useEffect, useRef, useState } from 'react';
import { listen } from '@tauri-apps/api/event';
import type { Snapshot } from '@sysctrl/shared/types';
import { command, demo, desktop, errorMessage } from './bridge';
import { demoSnapshot } from './demo';
import { HistoryStore } from './history';

export function useMonitor() {
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const [error, setError] = useState<string | null>(null);
  const history = useRef(new HistoryStore());

  useEffect(() => {
    let active = true;
    let unsubscribe: (() => void) | undefined;
    let timer: ReturnType<typeof setInterval> | undefined;
    let last = 0;
    const apply = (s: Snapshot) => {
      if (active && s.timestamp_ms > last) {
        last = s.timestamp_ms;
        history.current.addSnapshot(s);
        setSnapshot(s);
        setError(null);
      }
    };
    if (demo) {
      const now = Date.now();
      for (let seconds = 60; seconds > 0; seconds--) history.current.addSnapshot(demoSnapshot(now - seconds * 1000));
      apply(demoSnapshot(now));
      timer = setInterval(() => apply(demoSnapshot()), 1000);
    } else if (desktop) {
      void (async () => {
        const stop = await listen<Snapshot>('sysctrl://snapshot', event => apply(event.payload));
        if (!active) { stop(); return; }
        unsubscribe = stop;
        try { apply(await command<Snapshot>('get_snapshot')); } catch (e) { if (active) setError(errorMessage(e)); }
      })().catch(e => { if (active) setError(errorMessage(e)); });
      timer = setInterval(() => {
        if (active && last && Date.now() - last > 5000) {
          const gap: Snapshot = {
            timestamp_ms: Date.now(),
            demo: false,
            cpu: { usage_percent: null, temp_celsius: null, freq_mhz: null, core_count: 0, cores: [] },
            ram: { used_mb: 0, total_mb: 0, percent: null, model: null, speed_mhz: null },
            gpus: [],
            fans: [],
            disks: [],
            networks: [],
            batteries: [],
            collectors: [],
          };
          history.current.addSnapshot(gap);
          setSnapshot(gap);
          setError('Telemetry stopped updating. Restart SysCtrl or export a diagnostic report.');
        }
      }, 2000);
    } else {
      setError('Hardware readings are available in the desktop app. Add ?demo=1 to preview the interface with labeled sample data.');
    }
    return () => { active = false; unsubscribe?.(); if (timer) clearInterval(timer); };
  }, []);

  return { snapshot, error, history: history.current };
}
