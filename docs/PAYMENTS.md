# SysCtrl Pro accounts and payments

Selected account method: Google sign-in. Planned pricing: US$0.50 internationally or ₹49 in India, assumed to be a one-time purchase pending owner confirmation. Donations remain separate from Pro access.

The 0.5 beta is a free Pro preview. It does not charge users or claim paid activation. `/api/pro/checkout` returns 503 even if sign-in is configured. A successful Google login does not grant a paid entitlement.

## Google account setup

Create a Web application OAuth client in the owner's Google Cloud project. Configure the consent screen for SysCtrl, request only `openid email`, and add the exact redirect URI:

`https://sysctrl.arjundineshmenon1.chatgpt.site/api/pro/google/callback`

Set these values in the Site's server environment, never public configuration or source:

- `GOOGLE_CLIENT_ID`: the web application's client ID.
- `GOOGLE_CLIENT_SECRET`: the client secret, marked secret.
- `PRO_SESSION_SECRET`: a random 32-byte value encoded as 64 lowercase hexadecimal characters, marked secret.
- `PRO_SITE_ORIGIN`: `https://sysctrl.arjundineshmenon1.chatgpt.site` (no trailing slash).

Sign-in stays unavailable unless all four values are configured. The server uses authorization-code exchange with PKCE, a signed state cookie, Google's authenticated UserInfo endpoint, and a signed Secure/HttpOnly/SameSite session cookie. Email must be verified. Sessions expire after 24 hours; logout checks origin and CSRF. Google access tokens are not persisted. Complete real consent, logout, expired session, provider failure, and domain/production verification testing before enabling public accounts.

## Stripe and paid activation: still required

The owner must create and activate their Stripe account. No Stripe keys, products, or prices exist in this project yet. Complete the following together before enabling checkout:

1. Create USD and INR products/prices, verify currency minimums, fees, regional eligibility, tax treatment and final purchase terms in the owner's Stripe account. Confirm whether the selected price is one-time.
2. Connect the verified Google account identifier to a server-side customer record. Never use client-supplied email, success-page redirects, or donation screenshots as proof of purchase.
3. Implement Stripe-hosted Checkout with server-selected price IDs, idempotency, signed webhooks, duplicate/reordered event handling, and refund/dispute handling.
4. Implement server-issued signed entitlements, account/device activation, bounded offline validity and revocation. Verify the entitlement in the native backend before paid hardware operations. A frontend flag is insufficient.
5. Exercise purchase, failure, refund, account recovery and reinstall flows in Stripe test mode before using live keys. Only then open checkout and remove the free-preview status.

Reference: [Google web-server authorization](https://developers.google.com/identity/protocols/oauth2/web-server), [Google OpenID Connect](https://developers.google.com/identity/openid-connect/openid-connect).
