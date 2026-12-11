'use client';

import { memo, useEffect, useState } from 'react';
import { Heart, ExternalLink, MessageSquare } from 'lucide-react';
import { command, errorMessage } from '../lib/bridge';
interface ProductConfig { website_url: string | null; donation_qr?: { image_path: string } | null; donations: unknown[] }
let cachedConfig: Promise<ProductConfig> | null = null;
function loadConfig() { return cachedConfig ??= fetch(new URL('product.json', document.baseURI)).then(response => { if (!response.ok) throw new Error('Contribution options could not be loaded.'); return response.json() as Promise<ProductConfig>; }).catch(error => { cachedConfig = null; throw error; }); }
function Support({ onMessage }: { onMessage: (message: string) => void }) {
  const [config, setConfig] = useState<ProductConfig | null>(null); const [error, setError] = useState<string | null>(null);
  const [visible, setVisible] = useState(false);
  useEffect(() => { let active = true; void loadConfig().then(value => { if (active) setConfig(value); }).catch(e => { if (active) setError(errorMessage(e)); }); return () => { active = false; }; }, []);
  const donation = config?.donation_qr;
  const qr = donation?.image_path && /^\/(?!\/)[a-zA-Z0-9_./-]+\.(png|jpg|jpeg|webp)$/i.test(donation.image_path) ? donation.image_path : null;
  function open(destination: string) { void command('open_support', { destination }).catch(e => onMessage(errorMessage(e))); }
  return <>
    <section className="panel donation-panel"><span className="support-icon"><Heart size={24} /></span><h2>A small contribution goes a long way.</h2><p>SysCtrl’s core monitoring is free. Optional contributions help pay for development, testing hardware, and future improvements.</p>
      {qr ? <div className="donation-details donation-reveal"><div><button className="button primary" aria-expanded={visible} aria-controls="donation-code" onClick={() => setVisible(value => !value)}><Heart size={16} />{visible ? 'Hide donation QR' : 'Show donation QR'}</button><p>Verify the recipient in your payment app before paying.</p><p className="panel-note">Contributions are voluntary and do not unlock paid features.</p></div>{visible && <div id="donation-code"><img className="donation-qr" src={qr} alt="UPI donation QR code" width={264} height={264} /></div>}</div> : <div className="support-pending"><h3>{error ? 'Contribution options are unavailable' : config ? 'Donation details are being set up' : 'Loading contribution options...'}</h3><p>A verified payment QR will appear here when ready.</p></div>}
      {config && config.donations.length > 0 && config.website_url && <button className="button secondary" onClick={() => open('donate')}>Other ways to contribute <ExternalLink size={14} /></button>}
    </section>
    <section className="panel support-feedback"><div><MessageSquare size={20} /><h2>Feedback helps, too.</h2></div><p>Found an incorrect reading or have a useful idea? A clear bug report helps improve SysCtrl for everyone.</p><button className="button secondary" onClick={() => open('support')}>Report an issue <ExternalLink size={14} /></button></section>
    <p className="support-footnote">No account required for monitoring. No donation reminders interrupt your work.</p>
  </>;
}

export default memo(Support);
