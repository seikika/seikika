---
title: Secrets in connector config
description: Declare a logical secret name and read the resolved connector configuration.
sidebar:
  order: 3
---

A connector author defines which credential fields the reader needs. The operator chooses how to supply their values in each deployment. Publish the field names with logical placeholders, as in this example.

```yaml
config:
  privateKey: ${secret:github-app-private-key}
  token: ${secret:jira-app-token}
```

Read the resolved fields from `SEIKIKA_CONNECTOR_CONFIG` in your connector. Document which fields are required and give a clear configuration error if a required value is missing. Keep credential values out of logs and records.

To check a required field, try starting the connector with that field omitted in a disposable configuration. Its diagnostic should identify the missing field so the operator can fix the binding without exposing another credential.

During local development, supply a secret through its environment variable. For `${secret:jira-app-token}`, set `SEIKIKA_SECRET_JIRA_APP_TOKEN`. Seikika does not read secrets from files. See [Connector secrets](/operators/secrets/) for the naming rules and for the secret stores an operator can use.
