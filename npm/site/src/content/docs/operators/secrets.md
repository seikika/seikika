---
title: Connector secrets
description: Supply connector credentials through environment variables or a secret manager, kept in memory only.
sidebar:
  order: 7
---

Keep connector credentials outside the manifest. Put a logical name such as `${secret:github-app-private-key}` in the connector configuration. Seikika resolves it when the connector starts. The same manifest can run in different environments with different credentials.

## Supply a local or CI secret

Set an environment variable named `SEIKIKA_SECRET_` followed by the logical name in upper case, with hyphens as underscores. For `${secret:github-app-private-key}`, that is `SEIKIKA_SECRET_GITHUB_APP_PRIVATE_KEY`. An unresolved secret causes a warning and the connector configuration omits that value. If a connector cannot authenticate, check the variable name and the server process's access to the secret.

Seikika keeps secrets in memory. Each connector receives only its own resolved configuration, and starts with an environment that holds no `SEIKIKA_SECRET_*` variable. Seikika does not read secrets from files, because every connector runs as the server's user and could read a mounted file. If `SEIKIKA_SECRETS_DIR` is set, `seikika serve` stops with an error. On a platform that mounts secrets as files, such as a Cloud Run volume, expose each one as an environment variable instead.

## Supply secrets in a shared deployment

Set `SEIKIKA_SECRETS_CONFIG` to the path of a JSON or YAML configuration file. The lookup checks environment variables before configured providers, and keeps what a provider returns in memory. You can configure Vault, AWS Secrets Manager, Google Cloud Secret Manager, or Azure Key Vault. Map each logical name to the matching provider ID.

The [Google Cloud example](https://github.com/seikika/seikika/tree/main/examples/secret-vault-gcp) shows a worked configuration. For the provider fields and lookup order, see the [secrets configuration reference](https://github.com/seikika/seikika/blob/main/docs/design/secret-vault.md).
