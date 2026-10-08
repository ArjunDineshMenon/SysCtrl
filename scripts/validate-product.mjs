import { readFileSync, existsSync } from 'node:fs';
import { validateRelease } from './release-manifest.mjs';
import { verifyDonationQr } from './verify-donation-qr.mjs';
const product = JSON.parse(readFileSync(new URL('../public/product.json', import.meta.url)));
const release = JSON.parse(readFileSync(new URL('../public/releases.json', import.meta.url)));
function https(value) { try { return typeof value === 'string' && new URL(value).protocol === 'https:'; } catch { return false; } }
if (product.website_url !== null && !https(product.website_url)) throw new Error('Website link must use HTTPS');
if (product.download_base_url !== null && !https(product.download_base_url)) throw new Error('Download base must use HTTPS');
if ('repository_url' in product || 'support_url' in product || /github/i.test(JSON.stringify(product))) throw new Error('Public product configuration must not disclose the source repository');
for (const donation of product.donations) {
  if (!donation.label || !donation.amount || !https(donation.url)) throw new Error('Donation links require a label, amount, and HTTPS checkout URL');
  if (!['buy.stripe.com', 'checkout.stripe.com', 'donate.stripe.com', 'rzp.io', 'rzp.co', 'pages.razorpay.com', 'checkout.razorpay.com', 'razorpay.com'].includes(new URL(donation.url).hostname)) throw new Error('Unapproved donation checkout provider');
}
if (product.donation_qr != null) {
  const qr = product.donation_qr;
  if (Object.keys(qr).some(key => key !== 'image_path')) throw new Error('Donation details must be contained in the verified QR, not displayed in public configuration');
  if (!/^\/donations\/[a-zA-Z0-9._-]+\.(png|jpe?g|webp)$/i.test(qr.image_path) || !existsSync(new URL(`../public${qr.image_path}`, import.meta.url))) throw new Error('Donation QR must be an existing local image in public/donations');
}
validateRelease(release, product.download_base_url);
if (/github/i.test(JSON.stringify(release))) throw new Error('Public download metadata must not disclose the source repository');
const versions = [JSON.parse(readFileSync(new URL('../package.json', import.meta.url))).version,
  JSON.parse(readFileSync(new URL('../src-tauri/tauri.conf.json', import.meta.url))).version,
  readFileSync(new URL('../src-tauri/Cargo.toml', import.meta.url), 'utf8').match(/^version = "([^"]+)"/m)?.[1]];
if (new Set(versions).size !== 1) throw new Error('Application versions must match');
console.log('Product configuration and application versions verified');
verifyDonationQr();
