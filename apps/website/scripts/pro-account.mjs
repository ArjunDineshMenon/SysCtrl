// Self-contained for embedding in the downloadable Site worker. No client secrets
// are emitted into static assets. Purchases stay disabled until activation exists.
export default async function proAccount(request, env) {
  const url = new URL(request.url); const path = url.pathname;
  const json = (value, status = 200, headers = {}) => new Response(JSON.stringify(value), { status, headers: { 'content-type': 'application/json', 'cache-control': 'no-store', 'x-content-type-options': 'nosniff', ...headers } });
  const enc = new TextEncoder(); const now = Math.floor(Date.now() / 1000);
  const configured = typeof env.GOOGLE_CLIENT_ID === 'string' && env.GOOGLE_CLIENT_ID.endsWith('.apps.googleusercontent.com') &&
    typeof env.GOOGLE_CLIENT_SECRET === 'string' && env.GOOGLE_CLIENT_SECRET.length > 10 &&
    typeof env.PRO_SESSION_SECRET === 'string' && /^[a-f0-9]{64}$/.test(env.PRO_SESSION_SECRET) &&
    env.PRO_SITE_ORIGIN === url.origin && url.protocol === 'https:';
  const prices = { usd: { amount_minor: 50, label: 'US$0.50' }, inr: { amount_minor: 4900, label: '₹49' }, billing: 'one_time' };
  const b64 = bytes => btoa(String.fromCharCode(...new Uint8Array(bytes))).replaceAll('+', '-').replaceAll('/', '_').replaceAll('=', '');
  const unb64 = value => Uint8Array.from(atob(value.replaceAll('-', '+').replaceAll('_', '/')), c => c.charCodeAt(0));
  const random = () => b64(crypto.getRandomValues(new Uint8Array(32)));
  const cookie = name => request.headers.get('cookie')?.split(';').map(v => v.trim()).find(v => v.startsWith(name + '='))?.slice(name.length + 1);
  const key = async () => crypto.subtle.importKey('raw', enc.encode(env.PRO_SESSION_SECRET), { name: 'HMAC', hash: 'SHA-256' }, false, ['sign', 'verify']);
  async function sign(value) { const body = b64(enc.encode(JSON.stringify(value))); return body + '.' + b64(await crypto.subtle.sign('HMAC', await key(), enc.encode(body))); }
  async function verify(token) {
    try {
      if (!token || token.length > 4096 || !/^[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+$/.test(token)) return null;
      const [body, signature] = token.split('.');
      if (!await crypto.subtle.verify('HMAC', await key(), unb64(signature), enc.encode(body))) return null;
      const value = JSON.parse(new TextDecoder().decode(unb64(body)));
      return Number.isSafeInteger(value.exp) && value.exp > now ? value : null;
    } catch { return null; }
  }
  const flowCookie = value => `__Host-sysctrl-oauth=${value}; HttpOnly; Secure; SameSite=Lax; Path=/; Max-Age=${value ? 600 : 0}`;
  const sessionCookie = value => `__Host-sysctrl-account=${value}; HttpOnly; Secure; SameSite=Lax; Path=/; Max-Age=${value ? 86400 : 0}`;
  const redirect = (location, setCookie) => new Response(null, { status: 303, headers: { location, 'set-cookie': setCookie, 'cache-control': 'no-store', 'referrer-policy': 'no-referrer' } });
  if (path === '/api/pro/config' && request.method === 'GET') return json({ sign_in_available: configured, checkout_available: false, activation_available: false, prices });
  if (path === '/api/pro/checkout') return json({ error: 'Checkout is unavailable until Stripe and desktop activation are configured. No payment has been requested.' }, 503);
  if (!configured) return json({ error: 'Google sign-in is not configured yet. Monitoring and donation QR buttons remain available without an account.' }, 503);
  if (path === '/api/pro/google/start' && request.method === 'GET') {
    const state = random(), verifier = random();
    const target = new URL('https://accounts.google.com/o/oauth2/v2/auth');
    const params = { client_id: env.GOOGLE_CLIENT_ID, redirect_uri: `${url.origin}/api/pro/google/callback`, response_type: 'code', scope: 'openid email', state, code_challenge: b64(await crypto.subtle.digest('SHA-256', enc.encode(verifier))), code_challenge_method: 'S256', prompt: 'select_account' };
    for (const [name, value] of Object.entries(params)) target.searchParams.set(name, value);
    return redirect(target.toString(), flowCookie(await sign({ purpose: 'oauth', state, verifier, exp: now + 600 })));
  }
  if (path === '/api/pro/google/callback' && request.method === 'GET') {
    const flow = await verify(cookie('__Host-sysctrl-oauth'));
    const code = url.searchParams.get('code');
    if (!flow || flow.purpose !== 'oauth' || flow.state !== url.searchParams.get('state') || !code || code.length > 2048) return json({ error: 'Sign-in expired or could not be verified. Start again from the Pro page.' }, 400, { 'set-cookie': flowCookie('') });
    try {
      const response = await globalThis.fetch('https://oauth2.googleapis.com/token', { method: 'POST', headers: { 'content-type': 'application/x-www-form-urlencoded' }, body: new URLSearchParams({ client_id: env.GOOGLE_CLIENT_ID, client_secret: env.GOOGLE_CLIENT_SECRET, redirect_uri: `${url.origin}/api/pro/google/callback`, code, code_verifier: flow.verifier, grant_type: 'authorization_code' }), signal: AbortSignal.timeout(10000) });
      if (!response.ok) throw new Error('exchange');
      const tokens = await response.json();
      if (typeof tokens.access_token !== 'string' || tokens.access_token.length > 4096) throw new Error('token');
      // Identity comes from Google's authenticated UserInfo endpoint, never a
      // client-supplied email or an unverified JWT body. Access tokens are not stored.
      const userResponse = await globalThis.fetch('https://openidconnect.googleapis.com/v1/userinfo', { headers: { authorization: `Bearer ${tokens.access_token}` }, signal: AbortSignal.timeout(10000) });
      if (!userResponse.ok) throw new Error('identity');
      const user = await userResponse.json();
      if (user.email_verified !== true || typeof user.sub !== 'string' || !/^\d{1,64}$/.test(user.sub) || typeof user.email !== 'string' || user.email.length > 254) throw new Error('identity');
      const session = await sign({ purpose: 'account', sub: user.sub, email: user.email, csrf: random(), exp: now + 86400 });
      const headers = new Headers({ location: '/pro/', 'cache-control': 'no-store', 'referrer-policy': 'no-referrer' });
      headers.append('set-cookie', flowCookie('')); headers.append('set-cookie', sessionCookie(session));
      return new Response(null, { status: 303, headers });
    } catch { return json({ error: 'Google sign-in could not be completed. Please start again.' }, 502, { 'set-cookie': flowCookie('') }); }
  }
  const session = await verify(cookie('__Host-sysctrl-account'));
  if (!session || session.purpose !== 'account' || typeof session.sub !== 'string' || typeof session.csrf !== 'string') return json({ error: 'Sign in to your SysCtrl account.' }, 401);
  if (path === '/api/pro/account' && request.method === 'GET') return json({ email: session.email, csrf: session.csrf, pro_active: false, status: 'Pro checkout and desktop activation are not available yet.' });
  if (path === '/api/pro/logout' && request.method === 'POST') {
    if (request.headers.get('origin') !== url.origin || request.headers.get('x-csrf-token') !== session.csrf) return json({ error: 'Request could not be verified.' }, 403);
    return json({ signed_out: true }, 200, { 'set-cookie': sessionCookie('') });
  }
  return json({ error: 'Not found.' }, 404);
}
