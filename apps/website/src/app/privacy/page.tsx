import Link from 'next/link';
import { siteMetadata } from '../../lib/metadata';

export const metadata = siteMetadata({
  title: 'SysCtrl privacy — Your system stays yours',
  path: 'privacy/',
});

export default function PrivacyPage() {
  return (
    <>
      <section className="page-title">
        <span className="eyebrow">PRIVACY</span>
        <h1>Your system<br /><em>stays yours.</em></h1>
        <p>Here’s what stays on your computer, and what happens when you choose to share.</p>
      </section>
      <article className="prose">
        <h2>Desktop monitoring</h2>
        <p>SysCtrl reads local hardware and operating-system counters. Core monitoring does not require an account and does not upload readings, process lists, or hardware inventories.</p>
        <h2>Local storage</h2>
        <p>Preferences are saved in your operating system’s application configuration directory. Bounded session graphs and recent alert events are held in memory. Local diagnostic logs may contain collector failure details. Five optional tuning drafts per GPU are stored in the app’s local webview storage. Clear a profile from Tuning Pro to remove it.</p>
        <h2>Diagnostics and exports</h2>
        <p>Diagnostic reports omit hostnames, usernames, network names, process names, mount paths, and hardware identifiers. Review the preview before exporting or sharing. Other exports, such as process CSVs, may contain app names and should also be reviewed.</p>
        <h2>External links and updates</h2>
        <p>Support actions open your browser. When update checking is configured and requested, it contacts the release host. These services receive normal request information, including your IP address. Automatic signed updates are not currently configured.</p>
        <h2>This website</h2>
        <p>This website has no advertising scripts or application analytics. Optional Pro accounts use Google sign-in when configured. Sign-in requests your verified email and Google account identifier; access tokens are discarded after identity verification. A signed, secure, HttpOnly session cookie lasts up to 24 hours and signing out clears it. No hardware readings are sent to your account. The hosting provider and external services have their own privacy terms and may retain request logs.</p>
        <h2>Payments</h2>
        <p>If a donation QR is configured, your payment app and payment providers handle the transaction. A static QR does not provide SysCtrl with automatic payment confirmation. Hosted checkout may be introduced later with its provider and terms identified before use.</p>
        <h2>Questions?</h2>
        <p>Visit <Link href="/support/">help & feedback</Link>.</p>
      </article>
    </>
  );
}
