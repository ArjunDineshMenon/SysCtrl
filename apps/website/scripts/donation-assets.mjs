import { copyFile, mkdir, readFile } from 'node:fs/promises';

export async function copyDonationAsset({ productUrl, publicUrl, outputUrl }) {
  const product = JSON.parse(await readFile(productUrl, 'utf8'));
  const imagePath = product.donation_qr?.image_path;
  if (!imagePath) return;
  if (!/^\/donations\/[a-zA-Z0-9._-]+\.(png|jpe?g|webp)$/i.test(imagePath)) throw new Error('Donation QR must be a local image in public/donations');
  await mkdir(new URL('donations/', outputUrl), { recursive: true });
  await copyFile(new URL(imagePath.slice(1), publicUrl), new URL(imagePath.slice(1), outputUrl));
}
