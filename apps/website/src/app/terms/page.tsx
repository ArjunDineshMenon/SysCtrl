import Link from 'next/link';
import { siteMetadata } from '../../lib/metadata';

export const metadata = siteMetadata({
  title: 'SysCtrl terms — Clear expectations',
  path: 'terms/',
});

export default function TermsPage() {
  return (
    <>
      <section className="page-title">
        <span className="eyebrow">TERMS</span>
        <h1>Clear<br /><em>expectations.</em></h1>
        <p>A small project, with straightforward boundaries.</p>
      </section>
      <article className="prose">
        <h2>The software</h2>
        <p>Use is subject to the license included with your download. Available sensors depend on your hardware, drivers, and operating system. Current downloads are prerelease builds.</p>
        <h2>Voluntary contributions</h2>
        <p>Contributions support independent software development. They do not purchase a license, guarantee a feature or release date, or grant project ownership. No charitable or tax-deductible status is claimed.</p>
        <h2>Payment questions</h2>
        <p>Check the recipient and amount in your payment app before confirming a QR contribution. Keep the transaction reference for questions. Keep personal payment information private. Use <Link href="/support/">support</Link> to request a private contact.</p>
        <h2>Future paid features</h2>
        <p>Pro tuning and disk-management features are not currently sold. Planned one-time pricing is US$0.50 internationally or ₹49 in India. Final taxes, supported hardware, activation, and payment/refund terms will be published before checkout opens. The current Pro beta is a free preview. AMD tuning requires acceptance of its component terms in the app. A donation does not unlock future Pro features.</p>
        <h2>Release limitations</h2>
        <p>Read the published release notes before installing. A file checksum verifies integrity and is separate from code signing. Hardware tuning can affect stability. Disk changes can erase data; keep a separate backup and review the target and confirmation before applying a change. Unsupported operations remain unavailable.</p>
      </article>
    </>
  );
}
