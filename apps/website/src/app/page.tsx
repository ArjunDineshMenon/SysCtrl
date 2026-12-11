import Link from 'next/link';
import { href } from '@sysctrl/shared/site';
import { siteMetadata } from '../lib/metadata';

export const metadata = siteMetadata({ path: '' });

export default function HomePage() {
  return (
    <>
      <section className="hero">
        <Link className="release-pill" href="/changelog/">
          <span className="status-dot"></span> A new chapter for SysCtrl <span aria-hidden="true">↗</span>
        </Link>
        <h1>A little clarity<br />for your <em>computer.</em></h1>
        <p>See what’s happening. Find what matters.<br className="desktop-break" /> A quieter way to understand your everyday machine.</p>
        <div className="hero-actions">
          <Link className="button primary" href="/downloads/">Find your download <span aria-hidden="true">↓</span></Link>
          <a className="text-link" href="#a-clearer-view">Take a closer look <span aria-hidden="true">↘</span></a>
        </div>
        <div className="hero-meta"><span>Free core</span><span>Local by default</span><span>Windows · Linux · macOS*</span></div>
      </section>
      <section className="showcase-stage" aria-label="A preview of the SysCtrl app">
        <div className="showcase-caption"><span className="caption-dot"></span> Your computer, at a glance <span className="preview-label">Interface preview</span></div>
        <div className="app-showcase">
          <img
            src={href('screenshots/overview.png')}
            alt="SysCtrl Home showing processor, memory, graphics, network, and storage summaries, with separate Activity, Storage, Tuning, Support, and Settings sections. Sample readings are labeled as demo data."
            width={1440}
            height={1000}
            fetchPriority="high"
          />
        </div>
        <div className="showcase-footnote"><span>One calm place for the bigger picture.</span><span>Illustrative demo readings</span></div>
      </section>
      <section className="intro-section" id="a-clearer-view">
        <span className="eyebrow">MADE FOR THE EVERYDAY</span>
        <h2>Your computer has a lot to say.<br /><em>Let’s make it understandable.</em></h2>
        <p>Performance numbers should help, not overwhelm. SysCtrl brings your system’s activity together with room to breathe and details when you need them.</p>
      </section>
      <section className="editorial-features" aria-label="Inside SysCtrl">
        <article className="feature-row">
          <div className="feature-art activity-art" aria-hidden="true">
            <div className="mini-title">A moment on your machine<span>Live activity</span></div>
            <div className="mini-reading"><span>Processor</span><strong>24<small>%</small></strong></div>
            <svg viewBox="0 0 400 90" fill="none">
              <path d="M0 75L22 72L44 74L66 52L88 60L110 59L132 29L154 45L176 41L198 58L220 37L242 44L264 20L286 32L308 25L330 50L352 35L374 40L400 28" stroke="currentColor" strokeWidth="3" strokeLinejoin="round" />
            </svg>
            <div className="mini-footer"><span>A little busy. Easy to follow.</span><span>Sample view</span></div>
          </div>
          <div className="feature-copy">
            <span className="feature-number">01 / THE BIGGER PICTURE</span>
            <h2>Less hunting.<br />More understanding.</h2>
            <p>Processor, memory, graphics, and storage in clear sections. See what is busy, what has room, and which readings your hardware can share.</p>
            <Link className="text-link" href="/docs/#readings">Understand your readings <span aria-hidden="true">↗</span></Link>
          </div>
        </article>
        <article className="feature-row reverse">
          <div className="feature-art process-art" aria-hidden="true">
            <div className="mini-title">What’s using your resources?<span>Apps & processes</span></div>
            <div className="mini-process"><span className="mini-app-icon">B</span><span>Browser<small>A few tabs open</small></span><strong>512 MB</strong></div>
            <div className="mini-process"><span className="mini-app-icon peach">M</span><span>Music<small>A little background company</small></span><strong>148 MB</strong></div>
            <div className="mini-process"><span className="mini-app-icon sage">S</span><span>System<small>Keeping things moving</small></span><strong>96 MB</strong></div>
            <div className="mini-footer"><span>Search. Sort. See clearly.</span><span>Sample view</span></div>
          </div>
          <div className="feature-copy">
            <span className="feature-number">02 / A CLOSER LOOK</span>
            <h2>Find the busy apps.<br />Follow the changes.</h2>
            <p>Search running processes, compare resource use, and look back through session history. Helpful alerts keep the things you care about in view.</p>
            <Link className="text-link" href="/docs/#activity">Explore activity & history <span aria-hidden="true">↗</span></Link>
          </div>
        </article>
      </section>
      <section className="principles-section">
        <div>
          <span className="eyebrow">SMALL THINGS, CONSIDERED</span>
          <h2>Useful by nature.<br /><em>Quiet by design.</em></h2>
        </div>
        <div className="principles-list">
          <article><span aria-hidden="true">⌂</span><div><h3>At home on your computer</h3><p>Monitoring works locally, without an account. You decide what to export and share.</p></div></article>
          <article><span aria-hidden="true">◌</span><div><h3>Details, when you want them</h3><p>A simple overview up front. Hardware information, charts, and preferences a little further in.</p></div></article>
          <article><span aria-hidden="true">✳</span><div><h3>Free to use. Room to grow.</h3><p>Core monitoring stays free. Supported tuning and Windows partition tools are in the beta, with more hardware validation ahead.</p></div></article>
        </div>
      </section>
      <section className="closing-section">
        <span className="eyebrow">A GOOD PLACE TO START</span>
        <h2>Make yourself<br /><em>at home.</em></h2>
        <p>Pick your operating system and see what’s ready.<br />*Availability and sensor support vary by platform.</p>
        <Link className="button primary" href="/downloads/">Explore downloads <span aria-hidden="true">↓</span></Link>
        <Link className="closing-support" href="/donate/">Help this little project grow <span aria-hidden="true">♡</span></Link>
      </section>
    </>
  );
}
