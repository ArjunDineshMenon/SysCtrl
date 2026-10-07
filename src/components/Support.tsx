import { memo, useEffect, useState } from 'react';
import { Heart, Copy, ExternalLink, MessageSquare } from 'lucide-react';
import { command, errorMessage } from '../bridge';
interface ProductConfig { website_url: string | null; donation_qr?: { image_path: string; recipient_name: string; upi_id: string } | null; donations: unknown[] }
let cachedConfig: Promise<ProductConfig> | null = null;
function loadConfig() { return cachedConfig ??= fetch(new URL('product.json', document.baseURI)).then(response => { if (!response.ok) throw new Error('Contribution options could not be loaded.'); return response.json() as Promise<ProductConfig>; }).catch(error => { cachedConfig = null; throw error; }); }
function Support({ onMessage }: { onMessage: (message: string) => void }) {
  const [config, setConfig] = useState<ProductConfig | null>(null); const [error, setError] = useState<string | null>(null);
  useEffect(() => { let active = true; void loadConfig().then(value => { if (active) setConfig(value); }).catch(e => { if (active) setError(errorMessage(e)); }); return () => { active = false; }; }, []);
  const donation = config?.donation_qr;
  const qr = donation?.image_path && /^\/(?!\/)[a-zA-Z0-9_./-]+\.(png|jpg|jpeg|webp)$/i.test(donation.image_path) ? donation.image_path : null;
  async function copy() { try { if (!donation) return; await navigator.clipboard.writeText(donation.upi_id); onMessage('UPI ID copied'); } catch { onMessage('Could not copy automatically. Select and copy the UPI ID below.'); } }
  function open(destination: string) { void command('open_support', { destination }).catch(e => onMessage(errorMessage(e))); }
  return <>
    <section className="panel donation-panel"><span className="support-icon"><Heart size={24} /></span><h2>A small contribution goes a long way.</h2><p>SysCtrl’s core monitoring is free. Optional contributions help pay for development, testing hardware, and future improvements.</p>
      {donation ? <div className="donation-details">{qr && <img className="donation-qr" src={qr} alt={`UPI donation QR for ${donation.recipient_name}`} width={220} height={220} />}<div><h3>Donate with GPay or another UPI app</h3><p>Scan the QR, or use the UPI ID below. Verify the recipient in your payment app before paying.</p><dl className="details"><div><dt>Recipient</dt><dd>{donation.recipient_name}</dd></div><div><dt>UPI ID</dt><dd className="upi-id">{donation.upi_id}</dd></div></dl><button className="button secondary" onClick={() => void copy()}><Copy size={15} />Copy UPI ID</button><p className="panel-note">Contributions are voluntary. SysCtrl does not receive payment confirmation from this QR, and donations do not unlock paid features.</p></div></div> : <div className="support-pending"><h3>{error ? 'Contribution options are unavailable' : config ? 'Donation details are being set up' : 'Loading contribution options...'}</h3><p>The creator’s verified QR and payment details will appear here when supplied.</p></div>}
      {config && config.donations.length > 0 && config.website_url && <button className="button secondary" onClick={() => open('donate')}>Other ways to contribute <ExternalLink size={14} /></button>}
    </section>
    <section className="panel support-feedback"><div><MessageSquare size={20} /><h2>Feedback helps, too.</h2></div><p>Found an incorrect reading or have a useful idea? A clear bug report helps improve SysCtrl for everyone.</p><button className="button secondary" onClick={() => open('support')}>Report an issue <ExternalLink size={14} /></button></section>
    <p className="support-footnote">No account required for monitoring. No donation reminders interrupt your work.</p>
  </>;
}

export default memo(Support);
