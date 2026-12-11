'use client';

import { useEffect, useRef, useState } from 'react';
import { command, errorMessage } from '../lib/bridge';
import { bytes } from '../lib/format';
import type { DiskPartition, DiskResizeAssessment } from '@sysctrl/shared/types';

const MiB = 1024 * 1024;

// The parent keys this component by inventory revision and selected identities.
// A check from a previous selection must never supply a new selection's size.
export default function DiskResizeGuide({ diskId, partition, disabled, onUseSize }: {
  diskId: string; partition: DiskPartition; disabled: boolean; onUseSize: (sizeMiB: string) => void;
}) {
  const [assessment, setAssessment] = useState<DiskResizeAssessment | null>(null);
  const [checking, setChecking] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const alive = useRef(true);
  useEffect(() => { alive.current = true; return () => { alive.current = false; }; }, []);

  async function inspect() {
    if (checking || disabled) return;
    setChecking(true); setError(null); setAssessment(null);
    try {
      const result = await command<DiskResizeAssessment>('inspect_disk_resize', { diskId, partitionId: partition.id });
      if (!alive.current) return;
      if (result.disk_id !== diskId || result.partition_id !== partition.id || result.current_size_bytes !== partition.size_bytes) {
        setError('The partition changed. Refresh the disk map and check again.'); return;
      }
      setAssessment(result);
    } catch (e) { if (alive.current) setError(errorMessage(e)); }
    finally { if (alive.current) setChecking(false); }
  }

  return <section className="disk-resize-guide" aria-labelledby="resize-guide-title">
    <div className="panel-heading"><h3 id="resize-guide-title">{partition.is_boot ? 'Make room for Windows' : 'Check available space'}</h3>
      <button className="button secondary" disabled={disabled || checking} onClick={() => void inspect()}>{checking ? 'Checking sizes...' : 'Check resize limits'}</button></div>
    <p className="muted">Check how much this partition can grow or shrink. Checking does not change the disk and may take a moment.</p>
    {error && <p className="notice warning" role="alert">{error}</p>}
    {assessment && <div role="status">
      {assessment.blocked_reason && <p className="notice warning">{assessment.blocked_reason}</p>}
      <p>{assessment.explanation}</p>
      <dl className="details"><div><dt>Current size</dt><dd>{bytes(assessment.current_size_bytes)}</dd></div>
        {assessment.min_size_bytes !== null && <div><dt>Smallest supported size</dt><dd>{bytes(assessment.min_size_bytes)}</dd></div>}
        {assessment.max_size_bytes !== null && <div><dt>Largest supported size</dt><dd>{bytes(assessment.max_size_bytes)}</dd></div>}
        <div><dt>Available to add</dt><dd>{bytes(assessment.expandable_bytes)}</dd></div>
        {assessment.non_adjacent_free_bytes > 0 && <div><dt>Unallocated elsewhere</dt><dd>{bytes(assessment.non_adjacent_free_bytes)}</dd></div>}</dl>
      {assessment.expandable_bytes > 0 && assessment.max_size_bytes !== null && !assessment.blocked_reason &&
        <button className="button secondary" disabled={disabled || checking} onClick={() => onUseSize(String(Math.floor(assessment.max_size_bytes! / MiB)))}>Use maximum size</button>}
      <p className="panel-note">Sizes are a snapshot. Review a change to check the latest limits before applying.</p>
    </div>}
  </section>;
}
