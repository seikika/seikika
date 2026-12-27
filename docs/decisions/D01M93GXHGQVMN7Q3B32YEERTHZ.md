---
id: D01M93GXHGQVMN7Q3B32YEERTHZ
decided: 2026-12-05T16:34:40Z
---

# Credentials stay out of the connector protocol; a connector stores the credentials it rotates

## Context and Problem Statement

This settles G6, which [D01M939Q54YMW25S35NCQ97VXP5](./D01M939Q54YMW25S35NCQ97VXP5.md) left
undecided, and keeps [connector control](./D01M7V9MT880000000000000000.md) (D48),
[D01M8174KFJCBKKG37B9SS8P9RF](./D01M8174KFJCBKKG37B9SS8P9RF.md) (secret backends) and
[D01M8VTR44WHRZXHKDKCWYZ7JP0](./D01M8VTR44WHRZXHKDKCWYZ7JP0.md) (no file backend) as they are.
It applies [D01M938EYJJEDCA61SXAB3YS1F7](./D01M938EYJJEDCA61SXAB3YS1F7.md): the portal keeps no
durable state that a lost write would break. The designs are
[connector-control.md](../design/connector-control.md) §3 and
[secret-vault.md](../design/secret-vault.md) §7. This decision is about the box: what the wire
carries and what the portal writes.

**Problem.** Some OAuth providers replace a refresh token each time it is used and invalidate the
old one. GitHub's user access tokens work this way: "Once you use a refresh token, that refresh
token and the old user access token will no longer work." A connector that uses such a token must
keep the new one somewhere that survives a restart. Credentials reach a connector one way today:
the operator's secret backend resolves `${secret:…}` and the portal hands the connector its
config at start. Nothing writes back. Airbyte fills the gap with a protocol message
(`CONTROL` / `CONNECTOR_CONFIG`) that the platform saves as the connector's new config.

## Pros and Cons of the Options

| Option | What it costs |
|---|---|
| A protocol message the portal saves (Airbyte's way) | The portal becomes a secret writer. It needs write rights on the secret manager (AWS `secretsmanager:PutSecretValue`, Azure *Key Vault Secrets Officer*, Vault `create` and `update`), which a reader role lacks. The write has to be durable before the old token stops working, or the account must be authorized again. Concurrent refreshes need a compare-and-set. The env backend cannot be written at all. Every message path (logs, quarantine, problem responses, conformance transcripts, the docs sandbox) would carry secrets. Airbyte's own sync listener only logs a failed save and carries on |
| A side channel to the portal, outside the protocol | Keeps secrets out of protocol messages, but the portal is still the durable secret writer, with every other cost above |
| The connector stores what it rotates | One narrowly scoped write role per connector that rotates, held by that connector. The portal stays read-only on secrets and holds no durable credential state |

## Decision Outcome

**Decision.**

| Question | Answer |
|---|---|
| Does the connector protocol carry credentials? | No. No message type or field carries a credential or connector config, and no `welcome` feature adds one |
| How do credentials reach a connector? | One way, as before: the operator's secret backend, `${secret:…}`, and the resolved config at start. The portal never writes a secret |
| Who stores a credential the connector rotates? | The connector. A remote connector uses its own store. An in-image connector uses an opt-in token store: a library separate from `seikika-connect`, which writes to a secret manager with the connector's own scoped credential (given to it as `${secret:…}`), compare-and-set, and never to a file |
| When is the token store built? | When a connector first needs it. The expected first case is the org-owner GitHub user token that [Q14](../questions.md) considers |
| Which credentials do first-party connectors use? | Ones that do not rotate: a GitHub App's private key, or a static token. A first-party connector that needs a rotating credential ships with the token store |
| What does an adapter do with Airbyte's `CONNECTOR_CONFIG`? | Saves it through the token store, never through the protocol |
| When is this reopened? | If several connectors need to share one OAuth grant, so that a broker handing out short-lived access tokens pays for itself; or if operators cannot give a connector write access to a secret manager |

## Consequences

**Consequences.**

- An in-image connector with a rotating credential needs a writable secret manager; the env backend
  cannot hold the new value.
- Operators grant a scoped write role per rotating connector instead of one broad role to the portal.
- Q14's user-token route depends on the token store.
- `crates/seikika-connect-core/tests/probes/compat.rs` fails if a message type or field name in
  the connector message schema mentions a credential, secret, token, password, auth or config.

## Confirmation

**Evidence.**

| Claim | Source | Verified |
|---|---|---|
| GitHub user refresh tokens are single-use | [github/docs, refreshing-user-access-tokens.md](https://github.com/github/docs/blob/main/content/apps/creating-github-apps/authenticating-with-a-github-app/refreshing-user-access-tokens.md) | Read |
| Airbyte saves `CONNECTOR_CONFIG` from `check`, `discover` and syncs through its API; a failed save during a sync is logged and the sync continues | airbyte-platform at `63d665f6`: `ConnectorMessageProcessor.kt`, `ConnectorConfigUpdater.kt`, `AirbyteControlMessageEventListener.kt` | Read |
| AWS writes need `secretsmanager:PutSecretValue`, at most about once every 10 minutes | [botocore Secrets Manager model](https://github.com/boto/botocore/blob/develop/botocore/data/secretsmanager/2017-10-17/service-2.json) | Read |
| Azure *Key Vault Secrets User* only reads; *Secrets Officer* writes | [azure-docs built-in roles](https://github.com/MicrosoftDocs/azure-docs/blob/main/articles/role-based-access-control/built-in-roles/security.md) | Read |
| Vault KV v2 writes need `create`/`update`; `cas` serializes writers | [hashicorp/web-unified-docs](https://github.com/hashicorp/web-unified-docs/blob/1797e62fd989045c03ec53954723e54e1fb15450/content/vault/v2.x/content/docs/concepts/policies.mdx#L224-L235) | Read |
| First-party connectors use GitHub App keys or static tokens | `crates/seikika-connector-*/src/main.rs` | Read |
| RFC 9700 requires rotation or sender-constrained refresh tokens for public clients | [Editors' source](https://github.com/oauthstuff/draft-ietf-oauth-security-topics/blob/7c90ff1bd102bebfcc8c8c83ba1d91ad23112e44/A04_attacks-and-mitigations.md#L1274-L1315) | Unverified against the published RFC: rfc-editor.org is blocked from the session |
| GCP Secret Manager separates the roles that read and add versions | `AddSecretVersion` and `AccessSecretVersion` are separate RPCs | Role names unverified: the docs host is blocked |
