---
title: Sign people in from the browser
description: Connect a shared portal to your OpenID Connect provider so people sign in without an access proxy.
availability:
  requires: [browser-sign-in]
---

People can sign in to a shared portal with the identity provider your organization already uses. The portal supports any provider that implements OpenID Connect (OIDC), such as Okta, Keycloak, or Google.

If you already run Google Identity-Aware Proxy or Cloudflare Access in front of the portal, keep it. [Choose an authentication mode](/operators/access/#choose-an-authentication-mode) covers those modes.

## Before you start

You need:

- a portal served over HTTPS, with Postgres and an [authorization model](/operators/access/#configure-permissions)
- one catalog `User` for each person, with the email address the provider sends
- permission to register an application with the provider

GitHub.com accounts cannot sign in directly, because GitHub sends no OIDC ID token for a person. Use the identity provider behind your GitHub organization, or a broker such as [Dex](https://dexidp.io/docs/connectors/github/).

## Register the portal with the provider

Create a web application and enter these values:

| Setting | Value |
|---|---|
| Sign-in redirect URI | `https://portal.example.com/auth/callback` |
| Grant type | Authorization code |
| Scopes | `openid`, `email`, `profile` |

Copy the client ID, the client secret, and the issuer URL. Opening `<issuer>/.well-known/openid-configuration` in a browser must show a document whose `issuer` is the same URL, including any trailing slash.

## Configure the portal

Set these variables on every replica. Read the secret from your deployment's secret store.

```bash
SEIKIKA_AUTH_MODE=oidc
SEIKIKA_ISSUER=https://id.example.com
SEIKIKA_PUBLIC_URL=https://portal.example.com
SEIKIKA_OIDC_CLIENT_ID=seikika-portal
SEIKIKA_OIDC_CLIENT_SECRET=<client secret>
```

These settings are optional:

| Variable | Default | Use |
|---|---|---|
| `SEIKIKA_SESSION_TTL` | `12h` | How long a person stays signed in, from `5m` to `30d` |
| `SEIKIKA_OIDC_SCOPES` | `email profile` | Scopes to request besides `openid` |
| `SEIKIKA_SUBJECT_CLAIM` | `email` | The claim that identifies the person. Any other claim must contain the exact login of a catalog `User` |
| `SEIKIKA_AUDIENCE` and `SEIKIKA_JWKS_URL` | Unset | Set both to accept bearer tokens from the same issuer as well |

Leave `SEIKIKA_OIDC_CLIENT_SECRET` unset if the provider registered the portal as a public client.

## Check the result

1. Open the portal in a private window and select **Sign in**. After the provider's page, you return to the page you started from, and the header shows your user.
2. Open `/v1/me`. The `user` field contains your catalog identity.
3. Sign in as someone who is not in the catalog. The portal refuses and creates no session.
4. Select **Sign out**, then open `/v1/me` again. The response is HTTP 401.

| What you see | What to check |
|---|---|
| The server exits at startup and prints a variable name | That variable is missing or invalid. The public URL must use `https`, except on a loopback address |
| "Unavailable" when you select **Sign in** | The portal cannot reach the issuer, or the discovery document contains a different issuer |
| An error page from the provider about the redirect URI | The registered URI must match `SEIKIKA_PUBLIC_URL` followed by `/auth/callback` |
| The provider accepts you and the portal refuses | Exactly one catalog `User` must have that email, and the provider must not mark the email unverified |

## End sessions

Signing out ends the session on every replica. It does not sign the person out of the identity provider, so the next sign-in may not ask for a password.

Removing a person's `User` from the catalog blocks their requests after the next catalog update, even while their session is open. The provider cannot end a session itself.

To sign out one person now, delete their sessions in the portal's database. The subject is the claim value the provider sent.

```sql
DELETE FROM seikika.sessions WHERE subject = 'alice@example.com';
```

To sign out everyone, delete all rows. Changing the issuer, client ID, or subject claim also ends every earlier session.

A portal without Postgres keeps sessions in memory. A restart signs everyone out, and replicas do not share sessions.

## Call the API from a page

Scripts on the portal's own pages use the session automatically for reads. A request that changes something must also send the value of the `__Host-seikika-csrf` cookie in the `x-seikika-csrf` header. Without it, the response is HTTP 403 with the code `csrf`. Command-line tools and agents should use a [personal access token](/operators/access/#issue-a-personal-access-token).
