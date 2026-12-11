'use client';

import dynamic from 'next/dynamic';

const Shell = dynamic(() => import('./Shell'), {
  ssr: false,
  loading: () => <main className="panel empty-state" role="status">Starting SysCtrl…</main>,
});

export default function DesktopEntry({ version }: { version: string }) {
  return <Shell version={version} />;
}
