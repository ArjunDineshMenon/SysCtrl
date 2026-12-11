import { siteMetadata } from '../../lib/metadata';

export const metadata = siteMetadata({
  title: 'What’s next for SysCtrl',
  path: 'roadmap/',
});

export default function RoadmapPage() {
  return (
    <>
      <section className="page-title">
        <span className="eyebrow">WHAT’S NEXT</span>
        <h1>Small steps.<br /><em>Thoughtful progress.</em></h1>
        <p>A clear free core first. More powerful tools after the testing that earns your trust.</p>
      </section>
      <section className="roadmap-list" aria-label="Development milestones">
        <article>
          <span className="step">01</span>
          <div>
            <span className="tag">In progress</span>
            <h2>A polished free preview</h2>
            <p>A simple home view, readable activity, hardware details, session history, useful alerts, and local diagnostics. Windows is the commercial release focus, with Linux monitoring maintained.</p>
          </div>
        </article>
        <article>
          <span className="step">02</span>
          <div>
            <span className="tag">Release validation</span>
            <h2>A dependable daily companion</h2>
            <p>Physical-hardware coverage, measured resource use, installer testing, extended stability runs, platform signing, and signed-update setup. macOS needs its own native validation.</p>
          </div>
        </article>
        <article>
          <span className="step">03</span>
          <div>
            <span className="tag">Available</span>
            <h2>Voluntary support</h2>
            <p>The developer’s verified donation QR is available now. Hosted payment options follow when accounts are ready. Core monitoring remains free. Contributions are separate from future Pro purchases.</p>
          </div>
        </article>
        <article>
          <span className="step">04</span>
          <div>
            <span className="tag">0.5 preview</span>
            <h2>Supported hardware tuning</h2>
            <p>The 0.5 preview adds AMD voltage targets or offsets on compatible Windows ADLX drivers, five local draft profiles, sliders, and Linux NVIDIA support. NVIDIA voltage curves and manual fans remain planned. Google sign-in is the selected account method. Planned one-time pricing is US$0.50 internationally or ₹49 in India. Stripe, desktop activation, physical GPU testing, and recovery validation must be ready before sales.</p>
          </div>
        </article>
        <article>
          <span className="step">05</span>
          <div>
            <span className="tag">Windows 0.6 preview</span>
            <h2>Careful storage management</h2>
            <p>Windows 0.6 adds guided expansion checks, volume renaming without formatting, Windows drive optimization, and online NTFS error scans to the existing reviewed partition tools. Nonadjacent moves and bootable Windows-to-SSD migration need an offline engine with separate interruption and boot-recovery testing; they are not available yet.</p>
          </div>
        </article>
      </section>
    </>
  );
}
