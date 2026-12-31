---
title: Sign people in from the browser
description: Connect a shared portal to your OpenID Connect provider or to GitHub so people sign in without an access proxy.
availability:
  requires: [browser-sign-in]
---

People can sign in to a shared portal with the identity provider your organization already uses. The portal supports any provider that implements OpenID Connect (OIDC), such as Entra ID, Okta, Keycloak, or Google. It also supports [GitHub.com accounts](#sign-people-in-with-github). A portal uses one provider.

If you already run Google Identity-Aware Proxy or Cloudflare Access in front of the portal, keep it. [Choose an authentication mode](/operators/access/#choose-an-authentication-mode) covers those modes.

## Before you start

You need:

- a portal served over HTTPS, or on a loopback address such as `http://127.0.0.1:8080` to try it with an [authorization model](/operators/access/#configure-permissions)
- one catalog `User` for each person, with the email address the provider sends, or with their GitHub account ID. Users come from [catalog files](/operators/catalog-files/) or from a [Backstage you already run](/operators/migrate-from-backstage/). From 0.21, [Entra ID and Okta can send them](/operators/provisioning/)
- permission to register an application with the provider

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
| `SEIKIKA_SUBJECT_EXTERNAL_ID` | Unset | From release 0.21. A prefix such as `idp`. The person is then the one `User` whose `externalIds` contain the prefix, a colon and the claim's value. Use it with a claim that never changes, such as `oid` for Entra ID or `sub` for Okta. [Set it up](/operators/provisioning/#4-match-people-when-they-sign-in) |
| `SEIKIKA_AUDIENCE` and `SEIKIKA_JWKS_URL` | Unset | Set both to accept bearer tokens from the same issuer as well |

Then start the portal with `seikika serve`. Programs and agents keep using [personal access tokens](/operators/access/#issue-a-personal-access-token), which work in this mode too.

Leave `SEIKIKA_OIDC_CLIENT_SECRET` unset if the provider registered the portal as a public client.

## Sign people in with GitHub

Use this setup if people should sign in with their GitHub.com accounts. It replaces the two sections above. GitHub Enterprise Server is not supported. Connect the identity provider behind it instead.

A GitHub account proves who owns the account. It does not prove that the person still works for you, and your organization's single sign-on does not apply. The catalog decides who gets in, so remove people from the catalog when they leave, and [revoke their access tokens](/operators/access/#list-and-revoke-tokens).

1. In your GitHub organization's settings, open **Developer settings**, then **OAuth Apps**, and create an app. Set the authorization callback URL to `https://portal.example.com/auth/callback`. Copy the client ID and generate a client secret.
2. Add each person's numeric account ID to their catalog `User`. The `externalIds` list must contain `github-id:` followed by the ID. To look up an ID, run:

   ```bash
   gh api users/octocat --jq .id
   ```

   If a connector supplies your users and its records contain the ID, set the field in the `User` mapping:

   ```yaml
   set: "{'name': record.name, 'externalIds': ['github-id:' + string(record.githubId)]}"
   ```

   If your users come from Backstage, set `with.githubIds` on the [Backstage package](/packages/backstage/) to the name of its connector entry. The package then copies the `github.com/user-id` annotation, which Backstage's own GitHub sign-in uses, into a `github-node-id:` entry. Do this only if that Backstage reads its users from GitHub.com.
3. Set these variables on every replica:

   ```bash
   SEIKIKA_AUTH_MODE=github
   SEIKIKA_PUBLIC_URL=https://portal.example.com
   SEIKIKA_GITHUB_CLIENT_ID=<client id>
   SEIKIKA_GITHUB_CLIENT_SECRET=<client secret>
   ```

The portal matches the ID because it stays with the account. After someone renames their account, another person can claim the old username, so an entry such as `github:octocat` signs nobody in. Whoever can edit a user's `externalIds` decides which account signs in as that user. Limit who can change that source.

This sign-in was tested in a browser against a local stand-in for GitHub, with the same portal program you run. It has not been tried with an app registered on GitHub.com, so sign in once yourself before you invite others.

The portal requests no scopes and reads only the account's profile. Register an app that nothing else uses, so its tokens carry no other access. Tools and agents use [personal access tokens](/operators/access/#issue-a-personal-access-token) in this mode. `SEIKIKA_SESSION_TTL` works as described above.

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
| The provider accepts you and the portal refuses | Exactly one catalog `User` must have that email, and the provider must not mark the email unverified. With `SEIKIKA_SUBJECT_EXTERNAL_ID`, exactly one must have that external ID. With GitHub, exactly one must have your `github-id:` or `github-node-id:` entry |
| "Could not be verified" with GitHub | Read the server's log, which contains GitHub's error. `incorrect_client_credentials` means the client ID or secret is wrong |

## End sessions

Signing out ends the session on every replica. It does not sign the person out of the identity provider, so the next sign-in may not ask for a password.

Removing a person's `User` from the catalog blocks their requests after the next catalog update, even while their session is open. In release 0.20, a [personal access token](/operators/access/#list-and-revoke-tokens) issued under a name other than their email keeps working, so revoke those tokens too. From release 0.21, their [tokens stop with them](/operators/access/#what-happens-to-a-token-when-its-owner-leaves). The provider cannot end a session itself.

To sign out one person now, delete their sessions in the portal's database. The subject is the claim value the provider sent, or the account's IDs with GitHub, such as `github-id:583231 github-node-id:MDQ6VXNlcjU4MzIzMQ==`. Compare it without regard to case, because the portal shows the spelling of the catalog and stores the spelling of the provider. Check that the statement reports at least one deleted row.

```sql
DELETE FROM seikika.sessions WHERE lower(subject) = lower('alice@example.com');
```

To sign out everyone, delete all rows. Changing the issuer, client ID, subject claim, or external ID prefix also ends every earlier session.

A portal without Postgres keeps sessions in memory. A restart signs everyone out, and replicas do not share sessions.

## Call the API from a page

Scripts on the portal's own pages use the session automatically for reads. A request that changes something must also send the value of the `__Host-seikika-csrf` cookie in the `x-seikika-csrf` header. On `127.0.0.1` without HTTPS, the cookie is called `seikika-csrf`. Without it, the response is HTTP 403 with the code `csrf`. Command-line tools and agents should use a [personal access token](/operators/access/#issue-a-personal-access-token).
