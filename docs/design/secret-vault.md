# Secret vault for connector auth

**Layer:** operator SDLC (runtime binding) and package author SDLC (local env for connector authors).  
**Box vs tools:** this is the **box** — carrying and resolving secret *references* into connector
config. Cloud secret managers and Vault remain external **tools**; Seikika fits them behind one
trait.  
**Decision:** [D01M8174KFJCBKKG37B9SS8P9RF](../decisions/D01M8174KFJCBKKG37B9SS8P9RF.md) (extends D55).  
**Crate:** `crates/seikika-secrets`.
**Status:** implemented for env, Vault KV v2, AWS Secrets Manager, GCP Secret Manager,
Azure Key Vault.

## 1. Summary

Manifests keep `${env:…}` and `${secret:…}` placeholders through `build` (D55). At serve / report /
connector-test time, `resolve_config` expands them through a chained [`SecretBackend`] list.
Connectors keep stable logical names (`github-app-private-key`); operators map those names to
provider resources without editing connector code.

## 2. Resolution order (first hit wins)

1. After placeholder resolve, merge `SEIKIKA_CONNECTOR_CONFIG_OVERRIDES` (dev/test).
2. `${env:NAME}` → process environment.
3. `${secret:NAME}` → backend chain:
   1. **Env** — `SEIKIKA_SECRET_<NAME>` (`-` → `_`, uppercased)
   2. **Configured remotes** — Vault, AWS SM, GCP SM, Azure KV (order from config)

Values stay in memory (D01M8VTR44WHRZXHKDKCWYZ7JP0). In-image connectors run as the server's
user, so a mounted secrets file would be readable by every connector, not only the one it is
for. The server clears each connector's environment, sends it only its own resolved config over
the control channel, and confines it from other processes' memory and environment
(`confine.rs`). There is therefore no file backend: `SEIKIKA_SECRETS_DIR` and a configured
`{type: file}` backend are refused, and `seikika serve` stops with the reason.

Nesting: string leaves that are exactly `${…}` resolve recursively through objects and arrays.
Partial-string interpolation is unsupported.

Failure default: omit the key and warn. `secrets.required: true` / `SEIKIKA_SECRETS_REQUIRED=1`
fails instead.

## 3. Configuration

| Source | Purpose |
|---|---|
| `SEIKIKA_SECRETS_DIR` | Refused at start-up: there is no file backend (D01M8VTR44WHRZXHKDKCWYZ7JP0) |
| `SEIKIKA_SECRETS_CONFIG` | JSON/YAML path or inline JSON (`backends`, `map`, `required`, `refs`) |
| `SEIKIKA_SECRETS_REFS` | JSON logical → URI (`gcp-sm:projects/…/secrets/…`) |
| `SEIKIKA_GCP_SECRETS_PROJECT` + `SEIKIKA_GCP_SECRETS_MAP` | Opt-in GCP SM |
| `SEIKIKA_VAULT_ADDR` / `VAULT_TOKEN` | Opt-in Vault |
| `SEIKIKA_AWS_SECRETS_ENABLE` / `SEIKIKA_AWS_SECRETS_ENDPOINT` | Opt-in AWS SM |
| `SEIKIKA_AZURE_KEY_VAULT_URL` + token env | Opt-in Azure KV |

Remote backends use HTTPS via `reqwest` (Cargo features `vault` / `aws` / `gcp` / `azure`); there
are no cloud SDKs on the default CI path. Auth to the backend is env/workload-identity tokens
injected as headers; HTTP is pluggable for tests.

## 4. GCP worked example

See [examples/secret-vault-gcp](../../examples/secret-vault-gcp/README.md):

| `${secret:…}` | GCP SM id | Consumer |
|---|---|---|
| `github-app-private-key` | `seikika-github-app-pem` | `builtin:github` |
| `jira-app-token` | `seikika-jira-token` | example jira config |
| `gcp-sa-key` | `seikika-gcp-connector-sa` | example gcp config |

Seikika’s own access to SM should use ADC / Workload Identity. The GCP connector’s SA JSON is a
*payload* secret stored in SM, not the resolver’s credentials when avoidable.

## 5. Operator and package author SDLC modes

| Mode | Typical backends |
|---|---|
| Package author local | Env (`SEIKIKA_SECRET_<NAME>`) |
| CI | Env from the CI secret store; fakes in unit tests |
| Operator prod | GCP/AWS/Azure/Vault, or env from the platform's secret store |

## 6. Tests

`cargo test -p seikika-secrets` — unit fakes per backend, chain precedence, nested resolve,
redaction, wiremock HTTP for remotes.

## 7. Rotating credentials

Seikika resolves secrets and never writes them
([D01M93GXHGQVMN7Q3B32YEERTHZ](../decisions/D01M93GXHGQVMN7Q3B32YEERTHZ.md)). Some credentials
change as they are used: a provider that rotates refresh tokens invalidates the old one when it
issues the next. The connector that uses such a credential stores it, not the portal:

| Connector | Where the new value goes |
|---|---|
| Remote | The connector's own store |
| In-image | An opt-in token store, a library separate from `seikika-connect`, that writes to a secret manager with the connector's own scoped credential, passed as `${secret:…}`. It writes compare-and-set (Vault KV v2 `cas`) and never to a file: in-image connectors share the server's user, so a file is readable by every one of them ([D01M8VTR44WHRZXHKDKCWYZ7JP0](../decisions/D01M8VTR44WHRZXHKDKCWYZ7JP0.md)), and on Cloud Run it is lost at restart |

The token store is not built yet; the first connector that needs it brings it. First-party
connectors use credentials that do not rotate: a GitHub App's private key, or a static token. The
connector protocol carries no credentials, so neither the portal's secret role nor its messages
change when a connector rotates one.

## Sources

- [secret-vault-design.md](https://github.com/seikika/seikika) (project store design, mirrored here)
- D55 — placeholders until server start
- [v1-spec.md](../v1-spec.md) §5, §10.2
- [connector-control.md](./connector-control.md)
- GitHub user access tokens: a used refresh token stops working
  ([github/docs](https://github.com/github/docs/blob/main/content/apps/creating-github-apps/authenticating-with-a-github-app/refreshing-user-access-tokens.md)).
- Write permissions: AWS `secretsmanager:PutSecretValue`
  ([botocore model](https://github.com/boto/botocore/blob/develop/botocore/data/secretsmanager/2017-10-17/service-2.json)),
  Azure *Key Vault Secrets Officer*
  ([built-in roles](https://github.com/MicrosoftDocs/azure-docs/blob/main/articles/role-based-access-control/built-in-roles/security.md)).
