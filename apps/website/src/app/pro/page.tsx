import Link from 'next/link';
import { href } from '@sysctrl/shared/site';
import ProAccountBox from '../../components/ProAccountBox';
import { siteMetadata } from '../../lib/metadata';

export const metadata = siteMetadata({
  title: 'SysCtrl Pro — More control, carefully',
  path: 'pro/',
});

export default function ProPage() {
  return (
    <>
      <section className="page-title">
        <span className="eyebrow">SYSCTRL PRO · FREE PREVIEW</span>
        <h1>A little more<br /><em>control.</em></h1>
        <p>Graphics tuning with room to think. Try supported controls in the beta before Pro goes on sale.</p>
      </section>
      <article className="prose">
        <h2>Power, clocks, and voltage</h2>
        <p>Windows supports driver-reported NVIDIA power and clock controls, plus AMD voltage targets or offsets and maximum core frequency through compatible ADLX drivers. Linux supports compatible NVIDIA controls with driver permission. macOS tuning is unavailable. Availability depends on the GPU and installed driver.</p>
        <p>Five local profiles save drafts for each graphics card. Loading a draft does not apply it. Every hardware change needs your review. Editable voltage/frequency curves, manual fans, CPU tuning, and automatic startup changes remain unavailable.</p>
        <h2>Simple planned pricing</h2>
        <p><strong>US$0.50</strong> internationally, or <strong>₹49</strong> in India, as a planned one-time purchase. Final taxes and purchase terms will appear before checkout. Google sign-in will connect your purchase to your SysCtrl account.</p>
        <p>Payments and desktop activation are not live yet. The beta offers a free preview; a donation is voluntary and does not activate Pro.</p>
        <ProAccountBox signInHref={href('api/pro/google/start')} />
        <p>
          <Link className="button primary" href="/downloads/">Download the beta</Link>{' '}
          <Link href="/donate/">Support development</Link>
        </p>
        <h2>Clear limits</h2>
        <p>This is experimental hardware control, with driver limits and confirmation before each change. It does not yet reproduce every feature of a dedicated graphics tuning utility. Physical AMD and Linux hardware validation is still needed before a stable release.</p>
      </article>
    </>
  );
}
