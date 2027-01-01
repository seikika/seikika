---
title: Connector secrets
description: Supply connector credentials through environment variables or a secret manager, kept in memory only.
sidebar:
  order: 7
---

A development portal and a production portal can share a manifest even when they use different credentials. Put a name such as `${secret:github-app-private-key}` in the connector configuration. Supply the secret separately in each environment. Seikika resolves the name when the connector starts.

## Supply a local or CI secret

Set an environment variable named `SEIKIKA_SECRET_` followed by the logical name in upper case, with hyphens as underscores. For `${secret:github-app-private-key}`, that is `SEIKIKA_SECRET_GITHUB_APP_PRIVATE_KEY`. An unresolved secret causes a warning and the connector configuration omits that value. If a connector cannot authenticate, check the variable name and the server process's access to the secret.

Seikika keeps secrets in memory. Each connector receives only its own resolved configuration, and starts with an environment that holds no `SEIKIKA_SECRET_*` variable. All connectors run as the same user.

On Linux with Landlock, a connector cannot read the memory or environment of another. Set `SEIKIKA_CONNECTOR_CONFINEMENT=required` so that no connector starts without that protection. The default starts it anyway, and `/readyz` counts it as unconfined.

From release 0.21, a shared server on Linux 6.2 or later also keeps its state directory from connectors, and connectors cannot change the portal's files. Seikika does not read secrets from files, because every connector runs as the server's user and could read a mounted file. If `SEIKIKA_SECRETS_DIR` is set, `seikika serve` stops with an error. On a platform that mounts secrets as files, such as a Cloud Run volume, expose each one as an environment variable instead.

A running portal does not pass its own environment to connectors. For example, set `token: ${env:GITHUB_TOKEN}` in the manifest. The GitHub, GitLab and Git files connectors find `GITHUB_TOKEN` or `GITLAB_TOKEN` by themselves only under commands such as `seikika report`.

## Rotate a credential

The portal reads secrets when it starts. A connector that restarts keeps the old value.

1. Create the new credential beside the old one.
2. Update the secret store, then restart the instances one at a time.
3. Check in **Operations** that the connector completed a read. Then remove the old credential.

## Supply secrets in a shared deployment

Set `SEIKIKA_SECRETS_CONFIG` to the path of a JSON or YAML configuration file. The lookup checks environment variables before configured providers, and keeps what a provider returns in memory. You can configure Vault, AWS Secrets Manager, Google Cloud Secret Manager, or Azure Key Vault. Map each logical name to the matching provider ID.

Without a configuration file, each of these environment variables turns a provider on. `VAULT_ADDR` and `GOOGLE_CLOUD_PROJECT` do so too:

| Provider | Variable |
|---|---|
| Vault | `SEIKIKA_VAULT_ADDR` |
| AWS Secrets Manager | `SEIKIKA_AWS_SECRETS_ENABLE` |
| Google Cloud Secret Manager | `SEIKIKA_GCP_SECRETS_PROJECT` |
| Azure Key Vault | `SEIKIKA_AZURE_KEY_VAULT_URL` |

The [Google Cloud example](https://github.com/seikika/seikika/tree/main/examples/secret-vault-gcp) shows a worked configuration. For the provider fields and lookup order, see the [secrets configuration reference](https://github.com/seikika/seikika/blob/main/docs/design/secret-vault.md).
