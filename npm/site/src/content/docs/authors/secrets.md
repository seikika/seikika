---
title: Secrets in connector config
description: Declare a logical secret name and read the resolved connector configuration.
sidebar:
  order: 3
---

Your connector needs a credential. A developer might supply it on a laptop and an operator might deploy the same connector to several environments. Agree on the field name and let each operator choose how to supply the value. Publish a placeholder for each field.

```yaml
config:
  privateKey: ${secret:github-app-private-key}
  token: ${secret:jira-app-token}
```

Read the resolved fields from `SEIKIKA_CONNECTOR_CONFIG` in your connector. Document which fields are required and give a clear configuration error if a required value is missing. Keep credential values out of logs and records.

To check a required field, try starting the connector with that field omitted in a disposable configuration. Its diagnostic should identify the missing field so the operator can fix the binding without exposing another credential.

During local development, supply a secret through its environment variable. For `${secret:jira-app-token}`, set `SEIKIKA_SECRET_JIRA_APP_TOKEN`. Seikika does not read secrets from files. See [Connector secrets](/operators/secrets/) for the naming rules and for the secret stores an operator can use.
