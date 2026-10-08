import { readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { PNG } from 'pngjs';
import jsQR from 'jsqr';
// SHA-256 of the exact 76 decoded bytes in the user's original attachment.
const expected = '55f545024d1b85fc59b4881f1363626c877166768f6d1f4091fc841616f897c3';
export function verifyDonationQr() {
  const product = JSON.parse(readFileSync(new URL('../public/product.json', import.meta.url)));
  if (!product.donation_qr) return;
  const image = PNG.sync.read(readFileSync(new URL(`../public${product.donation_qr.image_path}`, import.meta.url)));
  function verify(data, width, height) {
    const decoded = jsQR(new Uint8ClampedArray(data), width, height);
    if (!decoded || createHash('sha256').update(Buffer.from(decoded.binaryData)).digest('hex') !== expected) throw new Error(`Donation QR payment payload did not verify at ${width}×${height}`);
  }
  verify(image.data,image.width,image.height);
  for (const size of [192,256,264,320]) {
    const data = new Uint8ClampedArray(size * size * 4).fill(255);
    const scale = Math.min(size/image.width,size/image.height);
    const width = Math.round(image.width*scale), height = Math.round(image.height*scale);
    const left = Math.floor((size-width)/2), top = Math.floor((size-height)/2);
    for (let y=0;y<height;y++) for (let x=0;x<width;x++) {
      const source=(Math.min(image.height-1,Math.floor(y/scale))*image.width+Math.min(image.width-1,Math.floor(x/scale)))*4;
      data.set(image.data.subarray(source,source+4),((y+top)*size+x+left)*4);
    }
    verify(data,size,size);
  }
  console.log('Donation QR matches the original payment payload at full size and four display sizes');
}
if (process.argv[1] && new URL(import.meta.url).pathname.endsWith(process.argv[1].replaceAll('\\','/').split('/').pop())) verifyDonationQr();
