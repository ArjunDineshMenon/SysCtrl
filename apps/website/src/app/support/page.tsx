import Link from 'next/link';
import product from '../../../../../public/product.json';
import { contactLink } from '@sysctrl/shared/site';
import { siteMetadata } from '../../lib/metadata';

export const metadata = siteMetadata({
  title: 'SysCtrl help & feedback',
  path: 'support/',
});

export default function SupportPage() {
  const support = contactLink((product as typeof product & { support_url?: string }).support_url);

  return (
    <>
      <section className="page-title">
        <span className="eyebrow">HELP & FEEDBACK</span>
        <h1>A better app,<br /><em>built together.</em></h1>
        <p>Tell us what happened, what confused you, and what would make your day easier.</p>
      </section>
      <article className="prose">
        <h2>Report a problem</h2>
        <p>Include your SysCtrl version, operating system, hardware category, steps to reproduce, and what you expected. Preview a diagnostic report in Settings before deciding whether to share it.</p>
        {support ? (
          <a className="button primary" href={support}>Contact support <span aria-hidden="true">↗</span></a>
        ) : (
          <div className="notice-box"><p>Private support details are being updated. Keep your diagnostic report on your device until a contact option is available here.</p></div>
        )}
        <h2>Something missing?</h2>
        <p>Sensor support varies by hardware and driver. Start with <Link href="/docs/#readings">the guide</Link>. A missing reading is useful feedback; it does not necessarily mean your device has failed.</p>
        <h2>Security and payment questions</h2>
        <p>Keep sensitive reports and transaction references private. Share them only through an agreed private support channel. Your payment app verifies the recipient before a QR contribution is confirmed.</p>
        <h2>Help test</h2>
        <p>Hardware testing, accessibility feedback, and clear bug reports all help. See <Link href="/roadmap/">what’s next</Link> for current priorities.</p>
      </article>
    </>
  );
}
