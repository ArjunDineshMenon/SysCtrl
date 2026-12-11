import {test} from 'node:test';
import assert from 'node:assert/strict';
import proAccount from './pro-account.mjs';
const origin='https://sysctrl.test';
const env={PRO_SITE_ORIGIN:origin, GOOGLE_CLIENT_ID:'test.apps.googleusercontent.com', GOOGLE_CLIENT_SECRET:'test-only-client-secret', PRO_SESSION_SECRET:'a'.repeat(64)};
const request=(path,options)=>new Request(origin+path,options);
test('missing credentials fail closed and checkout cannot charge even with configured sign-in',async()=>{
  const config=await(await proAccount(request('/api/pro/config'),{})).json();
  assert.equal(config.sign_in_available,false);assert.equal(config.checkout_available,false);
  assert.equal(config.prices.usd.amount_minor,50);assert.equal(config.prices.inr.amount_minor,4900);
  for(const vars of [{},env]) assert.equal((await proAccount(request('/api/pro/checkout',{method:'POST'}),vars)).status,503);
  assert.equal((await proAccount(request('/api/pro/google/start'),{})).status,503);
});
test('Google authorization uses state, PKCE, fixed callback and a secure signed cookie',async()=>{
  const start=await proAccount(request('/api/pro/google/start'),env);assert.equal(start.status,303);
  const target=new URL(start.headers.get('location'));assert.equal(target.origin,'https://accounts.google.com');
  assert.equal(target.searchParams.get('redirect_uri'),origin+'/api/pro/google/callback');assert.equal(target.searchParams.get('scope'),'openid email');
  assert.equal(target.searchParams.get('code_challenge_method'),'S256');assert.ok(target.searchParams.get('state').length>=40);
  const cookie=start.headers.get('set-cookie');assert.match(cookie,/HttpOnly; Secure; SameSite=Lax; Path=\//);
  const forged=await proAccount(request('/api/pro/google/callback?state=wrong&code=test',{headers:{cookie}}),env);assert.equal(forged.status,400);
  assert.equal((await proAccount(request('/api/pro/account',{headers:{cookie:'__Host-sysctrl-account=forged.fake'}}),env)).status,401);
});
test('verified Google identity creates a signed account session and logout enforces origin and CSRF',async()=>{
  const start=await proAccount(request('/api/pro/google/start'),env);const target=new URL(start.headers.get('location'));
  const original=globalThis.fetch;const calls=[];
  globalThis.fetch=async(url,options)=>{calls.push({url,options});return new Response(JSON.stringify(url.includes('/token')?{access_token:'test-only-access-token'}:{sub:'12345',email:'test@example.test',email_verified:true}),{headers:{'content-type':'application/json'}});};
  try {
    const callback=await proAccount(request('/api/pro/google/callback?code=test&state='+target.searchParams.get('state'),{headers:{cookie:start.headers.get('set-cookie')}}),env);
    assert.equal(callback.status,303);assert.equal(callback.headers.get('location'),'/pro/');assert.equal(calls.length,2);
    assert.equal(calls[0].options.body.get('code_verifier').length,43);
    const cookie=callback.headers.getSetCookie().find(v=>v.startsWith('__Host-sysctrl-account='));
    const account=await(await proAccount(request('/api/pro/account',{headers:{cookie}}),env)).json();
    assert.equal(account.email,'test@example.test');assert.equal(account.pro_active,false);assert.ok(account.csrf);
    assert.equal((await proAccount(request('/api/pro/logout',{method:'POST',headers:{cookie}}),env)).status,403);
    assert.equal((await proAccount(request('/api/pro/logout',{method:'POST',headers:{cookie,origin,'x-csrf-token':account.csrf}}),env)).status,200);
    globalThis.fetch=async(url)=>new Response(JSON.stringify(url.includes('/token')?{access_token:'test'}:{sub:'12345',email:'test@example.test',email_verified:false}));
    assert.equal((await proAccount(request('/api/pro/google/callback?code=test&state='+target.searchParams.get('state'),{headers:{cookie:start.headers.get('set-cookie')}}),env)).status,502);
  } finally { globalThis.fetch=original; }
});
