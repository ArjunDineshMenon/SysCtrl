import { readFileSync, existsSync } from 'node:fs';
import { validateRelease } from './release-manifest.mjs';
const product = JSON.parse(readFileSync(new URL('../public/product.json', import.meta.url)));
const release = JSON.parse(readFileSync(new URL('../public/releases.json', import.meta.url)));
function https(value) { try { return typeof value === 'string' && new URL(value).protocol === 'https:'; } catch { return false; } }
if (!https(product.repository_url) || !https(product.support_url)) throw new Error('Repository and support links must use HTTPS');
if (product.website_url !== null && !https(product.website_url)) throw new Error('Website link must use HTTPS');
for (const donation of product.donations) {
  if (!donation.label || !donation.amount || !https(donation.url)) throw new Error('Donation links require a label, amount, and HTTPS checkout URL');
  if (!['buy.stripe.com', 'checkout.stripe.com', 'donate.stripe.com', 'rzp.io', 'rzp.co', 'pages.razorpay.com', 'checkout.razorpay.com', 'razorpay.com'].includes(new URL(donation.url).hostname)) throw new Error('Unapproved donation checkout provider');
}
if (product.donation_qr != null) {
  const qr = product.donation_qr;
  if (typeof qr.recipient_name !== 'string' || !qr.recipient_name.trim() || !/^[a-zA-Z0-9._-]+@[a-zA-Z0-9.-]+$/.test(qr.upi_id)) throw new Error('Donation recipient and UPI ID are required');
  if (!/^\/donations\/[a-zA-Z0-9._-]+\.(png|jpe?g|webp)$/i.test(qr.image_path) || !existsSync(new URL(`../public${qr.image_path}`, import.meta.url))) throw new Error('Donation QR must be an existing local image in public/donations');
}
validateRelease(release, product.repository_url);
const versions = [JSON.parse(readFileSync(new URL('../package.json', import.meta.url))).version,
  JSON.parse(readFileSync(new URL('../src-tauri/tauri.conf.json', import.meta.url))).version,
  readFileSync(new URL('../src-tauri/Cargo.toml', import.meta.url), 'utf8').match(/^version = "([^"]+)"/m)?.[1]];
if (new Set(versions).size !== 1) throw new Error('Application versions must match');
console.log('Product configuration and application versions verified');
