'use client';

import Link from 'next/link';
import { usePathname } from 'next/navigation';
import { base } from '@sysctrl/shared/site';

function normalizedPath(pathname: string): string {
  const withoutBase = base && pathname.startsWith(base) ? pathname.slice(base.length) || '/' : pathname;
  return withoutBase.endsWith('/') ? withoutBase : `${withoutBase}/`;
}

export default function SiteNav() {
  const path = normalizedPath(usePathname() || '/');

  return (
    <nav aria-label="Main navigation">
      <Link aria-current={path === '/docs/' ? 'page' : undefined} href="/docs/">The guide</Link>
      <Link aria-current={path === '/donate/' ? 'page' : undefined} href="/donate/">
        Support us <span aria-hidden="true">♡</span>
      </Link>
      <Link className="nav-download" aria-current={path === '/downloads/' ? 'page' : undefined} href="/downloads/">
        Download <span aria-hidden="true">↓</span>
      </Link>
    </nav>
  );
}
