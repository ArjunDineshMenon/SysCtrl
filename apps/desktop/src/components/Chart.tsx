'use client';

import { useState } from 'react';
import { chartSegments, type Point } from '../lib/history';
import { number } from '../lib/format';
interface Props { points: Point[]; start: number; end: number; max?: number; maxGapMs?: number; color?: string; label: string; unit: string; compact?: boolean }
export default function Chart({ points, start, end, max, maxGapMs = 3500, color = 'blue', label, unit, compact = false }: Props) {
  const [hover, setHover] = useState<number | null>(null);
  const ceiling = max ?? points.reduce((highest, p) => Math.max(highest, p.value ?? 0), 1) * 1.2;
  const paths = chartSegments(points, start, end, ceiling, 600, 120, maxGapMs);
  const nearest = hover === null ? null : points.reduce<Point | null>((best, point) => !best || Math.abs(point.time - hover) < Math.abs(best.time - hover) ? point : best, null);
  const time = (t: number) => new Date(t).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
  return <div className={`chart ${color} ${compact ? 'compact' : ''}`}>
    {!compact && <div className="chart-scale"><span>{number(ceiling, unit)}</span><span>0{unit}</span></div>}
    <svg viewBox="0 0 600 120" preserveAspectRatio="none" role="img" aria-label={`${label} over time. Gaps indicate unavailable readings.`}
      onPointerMove={event => { const rect = event.currentTarget.getBoundingClientRect(); setHover(start + (event.clientX - rect.left) / rect.width * (end - start)); }} onPointerLeave={() => setHover(null)}>
      {[0, 40, 80, 120].map(y => <line key={y} x1="0" x2="600" y1={y} y2={y} className="gridline" />)}
      {paths.map((d, i) => <path key={i} d={d} fill="none" className="chart-line" vectorEffect="non-scaling-stroke" />)}
      {nearest && <line x1={(nearest.time - start) / (end - start) * 600} x2={(nearest.time - start) / (end - start) * 600} y1="0" y2="120" className="cursor-line" />}
    </svg>
    {!paths.length && <span className="chart-empty">Waiting for readings</span>}
    {nearest && <span className="chart-tooltip">{time(nearest.time)} · {number(nearest.value, unit, 1)}</span>}
    {!compact && <div className="chart-times"><span>{time(start)}</span><span>{time(end)}</span></div>}
  </div>;
}
