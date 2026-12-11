import type { Metadata, Viewport } from 'next';
import Link from 'next/link';
import type { ReactNode } from 'react';
import { href } from '@sysctrl/shared/site';
import SiteNav from '../components/SiteNav';
import { DEFAULT_DESCRIPTION, DEFAULT_TITLE } from '../lib/metadata';
import '../styles.css';

export const viewport: Viewport = {
  themeColor: '#f7f5f0',
};

export const metadata: Metadata = {
  ...(process.env.SITE_URL ? { metadataBase: new URL(process.env.SITE_URL) } : {}),
  title: DEFAULT_TITLE,
  description: DEFAULT_DESCRIPTION,
  icons: {
    icon: [{ url: href('favicon.svg'), type: 'image/svg+xml' }],
  },
};

export default function RootLayout({ children }: { children: ReactNode }) {
  return (
    <html lang="en">
      <body>
        <a className="skip" href="#content">Skip to content</a>
        <header className="site-header">
          <Link className="brand" href="/" aria-label="SysCtrl home">
            <svg className="brand-icon" viewBox="0 0 36 36" fill="none" aria-hidden="true">
              <rect width="36" height="36" rx="11" fill="currentColor" />
              <path d="M7 19h6l3-8 5 15 3-7h5" stroke="#f7f5f0" strokeWidth="2.3" strokeLinecap="round" strokeLinejoin="round" />
            </svg>
            <span>SysCtrl</span>
          </Link>
          <SiteNav />
        </header>
        <main id="content">{children}</main>
        <footer className="site-footer">
          <div className="footer-intro">
            <Link href="/" className="brand">SysCtrl<span className="small-leaf" aria-hidden="true">✳</span></Link>
            <p>A little clarity. A little less noise.</p>
            <small>Free core. No account required.</small>
          </div>
          <div className="footer-group">
            <span>Explore</span>
            <Link href="/downloads/">Downloads</Link>
            <Link href="/docs/">The guide</Link>
            <Link href="/changelog/">What’s new</Link>
            <Link href="/roadmap/">What’s next</Link>
          </div>
          <div className="footer-group">
            <span>Make it better</span>
            <Link href="/donate/">Support SysCtrl</Link>
            <Link href="/pro/">SysCtrl Pro</Link>
            <Link href="/support/">Help & feedback</Link>
            <Link href="/roadmap/">Future features</Link>
          </div>
          <div className="footer-bottom">
            <span>Independently built, thoughtfully growing.</span>
            <div>
              <Link href="/privacy/">Privacy</Link>
              <Link href="/terms/">Terms</Link>
            </div>
          </div>
        </footer>
      </body>
    </html>
  );
}
