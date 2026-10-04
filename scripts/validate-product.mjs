import { readFileSync } from 'node:fs';
const product = JSON.parse(readFileSync(new URL('../public/product.json', import.meta.url)));
const release = JSON.parse(readFileSync(new URL('../public/releases.json', import.meta.url)));
function https(value) { return typeof value === 'string' && new URL(value).protocol === 'https:'; }
if (!https(product.repository_url) || !https(product.support_url)) throw new Error('Repository and support links must use HTTPS');
if (product.website_url !== null && !https(product.website_url)) throw new Error('Website link must use HTTPS');
for (const donation of product.donations) {
  if (!donation.label || !donation.amount || !https(donation.url)) throw new Error('Donation links require a label, amount, and HTTPS checkout URL');
  if (!['rzp.io', 'rzp.co', 'pages.razorpay.com', 'checkout.razorpay.com', 'razorpay.com'].includes(new URL(donation.url).hostname)) throw new Error('Unapproved donation checkout provider');
}
if (release.schema_version !== 1 || !['stable', 'beta'].includes(release.channel)) throw new Error('Invalid release schema');
for (const asset of release.downloads) {
  if (!release.version || !release.published_at || !https(asset.url) || !/^[a-f0-9]{64}$/.test(asset.sha256) || !asset.minimum_os || !(asset.size_bytes > 0)) throw new Error('Incomplete release artifact metadata');
  if (!['linux', 'macos', 'windows'].includes(asset.platform)) throw new Error('Unsupported release platform');
}
const versions = [JSON.parse(readFileSync(new URL('../package.json', import.meta.url))).version,
  JSON.parse(readFileSync(new URL('../src-tauri/tauri.conf.json', import.meta.url))).version,
  readFileSync(new URL('../src-tauri/Cargo.toml', import.meta.url), 'utf8').match(/^version = "([^"]+)"/m)?.[1]];
if (new Set(versions).size !== 1) throw new Error('Application versions must match');
console.log('Product configuration and application versions verified');
