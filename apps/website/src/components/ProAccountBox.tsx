'use client';

import { useCallback, useEffect, useState } from 'react';

export default function ProAccountBox({ signInHref }: { signInHref: string }) {
  const [statusText, setStatusText] = useState('Checking sign-in availability…');
  const [showSignIn, setShowSignIn] = useState(false);
  const [showSignOut, setShowSignOut] = useState(false);
  const [signingOut, setSigningOut] = useState(false);
  const [csrf, setCsrf] = useState('');

  const refreshAccount = useCallback(async () => {
    setShowSignIn(false);
    setShowSignOut(false);
    try {
      const response = await fetch('/api/pro/config', { cache: 'no-store' });
      if (!response.ok || !(await response.json()).sign_in_available) {
        setStatusText('Google sign-in is being set up. You can use the beta and donate without an account.');
        return;
      }
      const accountResponse = await fetch('/api/pro/account', { cache: 'no-store' });
      if (accountResponse.status === 401) {
        setStatusText('Sign in with Google to prepare your SysCtrl account. Purchases are not available yet.');
        setShowSignIn(true);
        return;
      }
      if (!accountResponse.ok) throw new Error('Account unavailable');
      const account = await accountResponse.json();
      setCsrf(account.csrf);
      setStatusText(`Signed in as ${account.email}. ${account.status}`);
      setShowSignOut(true);
    } catch {
      setStatusText('Account services are unavailable. Monitoring and donations still work without signing in.');
    }
  }, []);

  useEffect(() => {
    void refreshAccount();
  }, [refreshAccount]);

  async function handleSignOut() {
    setSigningOut(true);
    try {
      const response = await fetch('/api/pro/logout', { method: 'POST', headers: { 'x-csrf-token': csrf } });
      if (!response.ok) throw new Error();
      setShowSignOut(false);
      setCsrf('');
      await refreshAccount();
    } catch {
      setStatusText('Could not sign out. Please try again.');
    } finally {
      setSigningOut(false);
    }
  }

  return (
    <section className="notice-box" aria-labelledby="account-heading">
      <h2 id="account-heading">Your Pro account</h2>
      <p id="account-status" role="status">{statusText}</p>
      <a className="button secondary" id="google-sign-in" href={signInHref} hidden={!showSignIn}>
        Continue with Google
      </a>
      <button
        className="button secondary"
        id="account-sign-out"
        type="button"
        hidden={!showSignOut}
        disabled={signingOut}
        onClick={() => void handleSignOut()}
      >
        Sign out
      </button>
      <p>
        <button className="button secondary" type="button" disabled>
          Stripe checkout coming soon
        </button>
      </p>
    </section>
  );
}
