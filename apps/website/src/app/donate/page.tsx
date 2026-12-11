import Link from 'next/link';
import product from '../../../../../public/product.json';
import { href } from '@sysctrl/shared/site';
import DonationQrReveal from '../../components/DonationQrReveal';
import { siteMetadata } from '../../lib/metadata';

interface Donation { label: string; amount: string; url: string }
interface DonationQr { image_path: string }

export const metadata = siteMetadata({
  title: 'Support SysCtrl — Help a little project grow',
  path: 'donate/',
});

export default function DonatePage() {
  const donations = product.donations as Donation[];
  const qr = (product as typeof product & { donation_qr?: DonationQr | null }).donation_qr;

  return (
    <>
      <section className="page-title centered">
        <span className="eyebrow">INDEPENDENTLY BUILT</span>
        <h1>A little support.<br /><em>A lot of possibility.</em></h1>
        <p>If SysCtrl makes your day a little easier, you can help it grow. Every contribution is voluntary. Core monitoring stays free.</p>
      </section>
      <section className="donation-panel">
        <div className="donation-intro">
          <span className="donation-heart" aria-hidden="true">♡</span>
          <h2>Help keep things moving.</h2>
          <p>Support goes toward development time, hardware testing, and better releases for more computers.</p>
        </div>
        {qr?.image_path ? (
          <DonationQrReveal qrSrc={href(qr.image_path)} />
        ) : (
          <div className="pending-payment">
            <span className="tag">Coming soon</span>
            <h3>The donation QR is on its way.</h3>
            <p>A donation QR has not been added yet. There is no active payment request on this page.</p>
          </div>
        )}
        {donations.length > 0 && (
          <div className="donation-options">
            {donations.map(d => (
              <a key={`${d.label}-${d.url}`} className="button secondary" href={d.url} rel="noopener noreferrer">
                {d.amount} · {d.label} <span aria-hidden="true">↗</span>
              </a>
            ))}
          </div>
        )}
      </section>
      <section className="support-alternatives">
        <div>
          <h2>There’s more than one<br />way to help.</h2>
          <p>Good feedback is a contribution, too. Tell us what feels confusing, share a reproducible bug, or help test on your hardware.</p>
        </div>
        <Link className="button secondary" href="/support/">Help & feedback <span aria-hidden="true">↗</span></Link>
      </section>
      <article className="prose compact">
        <h2>A few clear expectations</h2>
        <p>Contributions support independent software development. They are separate from future Pro purchases and do not promise a feature, a release date, or charitable tax status.</p>
        <p>Hosted payments may be added later. Pricing, licensing, and payment support terms will be published before Pro is sold.</p>
        <p><Link href="/terms/">Read the terms</Link> · <Link href="/support/">Contact & support</Link></p>
      </article>
    </>
  );
}
