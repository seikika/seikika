---
title: Authentication and authorization
description: Choose how callers sign in and verify what each caller can read in a shared portal.
sidebar:
  order: 6
---

Someone signs in to your portal. Can they see a private repository? Can they approve a deployment?

**Authentication** identifies the caller. **Authorization** determines what that caller can see and do. Configure both before sharing a portal.

:::caution
Development mode accepts the caller's claimed identity. Keep it on a loopback address and leave `SEIKIKA_ALLOW_DEV_AUTH_OFF_LOOPBACK` unset on shared deployments. Shared authentication modes require an authorization model at startup. Set `SEIKIKA_ALLOW_UNRESTRICTED=1` only on a portal where every authenticated caller should have administrator access.
:::

## Choose an authentication mode

Set `SEIKIKA_AUTH_MODE` explicitly for a shared portal. The default is `dev` on loopback addresses and `token` elsewhere.

| Mode | Caller supplies | Operator configures |
|---|---|---|
| `dev` | A development identity, such as CLI `--as alice` | A private loopback listener for fixture work |
| `token` | A personal access token in an HTTP Bearer header or `SEIKIKA_TOKEN` for the CLI | A token tied to a user and a secure way to give it to that user |
| `oidc` | An OpenID Connect (OIDC) token, or a personal access token | `SEIKIKA_ISSUER`, `SEIKIKA_AUDIENCE`, `SEIKIKA_JWKS_URL` (an `https://` or `file:///` address), and optionally `SEIKIKA_SUBJECT_CLAIM`. From release 0.21, also `SEIKIKA_SUBJECT_EXTERNAL_ID`. Browser sign-in needs other settings |
| `iap-google` | The signed assertion from Google Identity-Aware Proxy | The proxy and `SEIKIKA_AUDIENCE` |
| `cloudflare-access` | The signed assertion from Cloudflare Access | `SEIKIKA_CF_TEAM_DOMAIN`, such as `https://acme.cloudflareaccess.com`, and `SEIKIKA_AUDIENCE` |

The `oidc` mode accepts bearer tokens, for the API and agents. Seikika also [signs people in from the browser](/operators/browser-sign-in/) with the same provider, or with GitHub in the `github` mode.

An email must identify exactly one catalog User. By default, Seikika looks up the token’s `email` claim and ignores case for ASCII letters. If two addresses differ only in case, the claim must match one exactly. No match or more than one match returns HTTP 403.

Use an issuer that verifies who owns the address. When OIDC uses email as the subject, the portal checks `email_verified`. If present, it must be the boolean value `true`. The portal accepts tokens without this claim and logs a warning the first time it sees one.

A custom login claim must contain the exact bare login of an existing catalog User. For example, the claim for `user:alice` must be `alice`.

From release 0.21, a claim that never changes can match an entry in a User's `externalIds` instead. [Match people when they sign in](/operators/provisioning/#4-match-people-when-they-sign-in).

Confirm the mapped portal identity with `GET /v1/me` before granting access. Keep the portal behind HTTPS and prevent clients from bypassing the access proxy. See the [authentication implementation](https://github.com/seikika/seikika/blob/main/crates/seikika-authz/src/authn.rs) for exact header names and token validation.

Apply authentication changes on every replica. Drain instances using the old issuer, audience, subject claim or static token configuration before relying on a revocation. These settings belong to the serving process and are separate from the catalog policy digest.

## Configure permissions

Your model decides what a new person sees. The [example model](https://github.com/seikika/seikika/blob/main/examples/reference-portal/authz/model.fga) lets everyone who signs in see every repository, and shows details only to the owning group and administrators. If that is too open, change `can_view` before you invite people. The same checks apply to pages, the API, search and MCP.

An administrator is anyone with the `admin` relation on the portal. Add the first one as a relationship in the manifest, where `acme` is the portal's `name`:

```yaml
authz:
  model: authz/model.fga
  tuples:
    - static:
        - {user: "user:grace", relation: admin, object: "portal:acme"}
```

Use the exact ID that `/v1/me` shows as `user` for that person. In a portal built from Backstage catalog files it holds the email, such as `user:grace@acme.example`. `seikika validate` does not check that the person exists. After the change, `/v1/me` shows `"admin":true`.

One portal has one catalog and one set of administrators. It has no tenants. For separate administrators or data, run one portal with its own database for each unit. [Join their reports in a parent](/concepts/federation/)

1. Add `authz` to the manifest and supply an OpenFGA model and its relationships. OpenFGA checks access based on relationships between people, groups, and catalog entities. Use the [reference portal's model and tests](https://github.com/seikika/seikika/tree/main/examples/reference-portal/authz) as a starting point.
2. Ensure the OpenFGA executable is available to the server. Set `SEIKIKA_OPENFGA_BIN` to its path when needed. The server starts OpenFGA and loads the model.
3. Verify one allowed and one denied or redacted read as different callers. Check the scorecard details as well as the entity itself. A caller may be able to see a score while its evidence stays restricted.

**A rule under `authz.tuples` reads an entity's fields, not its relations.** To grant access through a relation, also keep the IDs of its targets in a field. If a rule fails for an entity, it grants nothing, and the entity can disappear for everyone, administrators included. `validate` does not notice. Look for the error in **Operations**, in `seikika report` or in the server log.

**Some answers show more than the policy allows.** `GET /v1/ops/derived` gives administrators the whole catalog, also entities that `can_view` hides from them. A [plan against the running portal](/operators/portal/#3-compare-against-the-running-portal) returns changes that can reveal hidden entities, field values and permissions. A report that `seikika report` writes contains every entity, because a file cannot know its reader. Make someone an administrator, or publish a report, only if they may read everything.

### Let members own their team's page

`can_view_details` decides who sees the owner-only fields of an entity, and what a panel or a [surface](/operators/surfaces/) shows to owners alone. A type without that relation leaves them to administrators. For a team's own page, add one line to `type group` in the model:

```text
type group
  relations
    define member: [user, group#member]
    define can_view_details: member
```

`seikika init` writes this line for a new portal over catalog files. A member of a child group is a member of its parents, so they also see the owner-only fields of those.

Seikika also [lets a group read one restricted field](/operators/restricted-fields/) without making its members administrators.

## Issue a personal access token

Use the same Postgres database as the portal. In a trusted operator shell, set `DATABASE_URL` to the portal's database. `token create` reads the connection URL from that variable.

```bash
seikika token create --user alice@acme.example --label "Alice's scripts" --expires-in 90d
```

The command prints the token once. Postgres stores its hash. Give the token to the named user through your secret distribution process. The [HTTP API reference](/users/api/) shows how to use it.

Use the email of a person's catalog `User` for a personal token. It stops working when that `User` leaves the catalog. A name that is no `User`'s login, such as `deploy-script`, suits a program. A token for such a name does not depend on the catalog, so it keeps reading what every signed-in person can read until it expires or you revoke it. A token without `--expires-in` never expires.

From release 0.24, `seikika token create` says so when you leave the option out. To require an expiry on every new token, set `SEIKIKA_TOKEN_MAX_TTL` (such as `90d`) in the environment where you create tokens. The command then refuses a token without `--expires-in`, or with a longer one. It does not change tokens that exist, and a person who runs the command without that setting is not held to it.

### List and revoke tokens

From release 0.20, the CLI lists the tokens in the portal's database and revokes them. The next request with a revoked token gets HTTP 401.

```bash
seikika token list
seikika token revoke 3f9a1c0b7d24
seikika token revoke --user alice@acme.example
```

`token list` prints an ID for each token, never the token itself. From release 0.21, it also shows the person who holds it, once the catalog has been updated after the token was issued.

### What happens to a token when its owner leaves

From release 0.21, a token belongs to a person if its name is their email or login. The portal records who that is.

| What happens | What the token does |
|---|---|
| The person leaves the catalog | It gets HTTP 403 |
| The same person returns, also under a new login | It works again |
| Somebody else gets the same login or email | It stays blocked. The new person needs a token of their own |
| The name was never a person's | It keeps working. Use such names for programs |

The portal recognizes a person by the `externalIds` of their `User`. Without them it has only the user's ID to go by, so somebody who gets the same login later also gets the old token. In both cases, revoke the tokens of a person who will not return.

Three kinds of tokens need your attention:

- **People who left before the upgrade to release 0.21.** The portal cannot know whose tokens those were. Revoke them before you upgrade.
- **A change of identity provider.** If it replaces every ID in `externalIds`, issue new tokens.
- **Tokens in `SEIKIKA_PATS`.** They follow the name and not the person. Give people tokens from `seikika token create`.

### Revoke a token in release 0.19 and earlier

Change the row in the database:

```sql
UPDATE seikika.tokens SET revoked_at = now() WHERE subject = 'alice@acme.example' AND revoked_at IS NULL;
```

A token in `SEIKIKA_PATS` ends when you remove it from the variable and restart every instance. When someone leaves, remove their `User` from the catalog's source, revoke their tokens under each name you used, and [end their sessions](/operators/browser-sign-in/#end-sessions).

### Give a parent portal a read token

A parent portal that reads this portal's report (a `url` entry under `federation.reportSources`) needs its own token. Limit the token to the report and give it an expiry:

```bash
seikika token create --user division --label "Division parent reader" \
  --scope report:read --expires-in 90d
```

A `report:read` token can make `GET` requests to `/v1/views/report` and `/v1/views/report/children/{key}`. Any other request, MCP included, gets HTTP 403 with the code `insufficient-scope`. After the token expires, every request gets HTTP 401 with the code `token-expired`. To check a new token, read the report with it (HTTP 200), then `/v1/views/home` (HTTP 403).

A `read` token can make `GET` and `HEAD` requests to `/v1`, except connector commands and the audit log, and ask for a refresh with `POST /v1/entities/{id}/refresh`. It can't ingest or run actions. Those requests get HTTP 403 `insufficient-scope`. In the Next edition it also works with the CLI's read commands, such as `seikika get` and `seikika query`, and with the agent tools, except those that preview, run or follow an action or record a decision. Older portals answer those with the same 403, because they use MCP. It can also call a [surface](/operators/surfaces/) with any method, which 0.19 refused. The surface then reads the catalog as that person and can't write to Seikika, but it can change data of its own unless it checks the token's scope.

In the Next edition, an `audit:read` token can read the [audit log](https://seikika.com/next/operators/audit-log/) and nothing else, if its user may read it. The log also shows who was refused.

Responses to an expiring token carry a `seikika-token-expires` header. The parent shows that time as `tokenExpires` on the source and adds a `warning` once expiry is seven days away.

Issue a new token before then. Store it in the environment variable that the source's `token` field refers to. A portal without Postgres takes the same limits in `SEIKIKA_PATS`, for example `division=<token>;scope=report:read;expires=2027-03-01T00:00:00Z`.

Make each token yourself as `tbx_` and a random value, such as `echo "tbx_$(openssl rand -hex 24)"`. A token that does not start with `tbx_` gets HTTP 401. Separate several entries with commas.

Keep [connector secrets](/operators/secrets/) separate from user credentials. For vulnerability reporting, follow the [security policy](https://github.com/seikika/seikika/security/policy).

## Roll out a shared policy on Postgres

A portal's policy is its manifest and its OpenFGA model. The database remembers each policy it has served, as a digest. Since 0.21, restarting the portal with a policy it has never served activates that policy. So to roll out a change, start the new instances, then retire the old ones. In 0.20 and earlier, each change needs the approval below.

**A policy that was replaced returns only with your approval.** An old instance that restarts during a rollout therefore can't take the portal back. It answers HTTP 503 with the code `policy-not-approved`. Undoing an edit counts as a return too.

To go back to an earlier policy:

1. Start an instance with the earlier manifest and model. Its log names the setting to use, such as `SEIKIKA_REPLACES_POLICY=984c47ff1643`. The value is the digest of the active policy, which `GET /v1/snapshot` gives as `manifest_hash`.
2. Check that this is the policy you want to replace.
3. Restart the instance with that setting, and remove it once the portal is ready.

After each change, check that `/readyz` answers 200 and that `GET /v1/snapshot` has a new `manifest_hash`. Then try one operation that should be allowed and one that should not.

**To approve every change,** also a new one, set `SEIKIKA_POLICY_CHANGES=approved` on all instances. A changed policy then waits for `SEIKIKA_REPLACES_POLICY` as well. Choose this where people deploy who should not change access unnoticed.

During the first upgrade from a release without a publication head, stop the old instances before you start the new release.

The database records the portal name and OpenFGA store on first startup. Retain that portal name when upgrading. To serve a renamed portal, provision a separate database.
