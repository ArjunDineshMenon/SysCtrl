import Link from 'next/link';

export default function NotFound() {
  return (
    <section className="page-title centered">
      <span className="eyebrow">PAGE NOT FOUND</span>
      <h1>Nothing here.<br /><em>Let’s head back.</em></h1>
      <p>The page you requested is unavailable.</p>
      <p>
        <Link className="button primary" href="/">Return home</Link>
      </p>
    </section>
  );
}
