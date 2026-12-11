'use client';

import { useState } from 'react';

export default function DonationQrReveal({ qrSrc }: { qrSrc: string }) {
  const [open, setOpen] = useState(false);
  const [loaded, setLoaded] = useState(false);

  function toggle() {
    setOpen(prev => {
      const next = !prev;
      if (next) setLoaded(true);
      return next;
    });
  }

  return (
    <div className="donation-reveal">
      <button
        className="button primary"
        type="button"
        aria-expanded={open ? 'true' : 'false'}
        aria-controls="donation-qr"
        data-reveal-qr
        onClick={toggle}
      >
        {open ? 'Hide donation QR' : <>Show donation QR <span aria-hidden="true">↗</span></>}
      </button>
      <div className="qr-panel" id="donation-qr" hidden={!open}>
        <img
          src={loaded ? qrSrc : undefined}
          data-src={qrSrc}
          width={256}
          height={256}
          alt="Donation QR code"
        />
        <div>
          <span className="eyebrow">SCAN WITH YOUR PAYMENT APP</span>
          <p>Your payment app shows the recipient before you confirm. Check that information there before paying.</p>
          <p className="small-print">
            A QR contribution supports development. SysCtrl does not receive automatic payment confirmation and it does not unlock Pro.
          </p>
        </div>
      </div>
    </div>
  );
}
