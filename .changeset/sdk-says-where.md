---
"@seikika/connector": patch
"seikika-connector": patch
---

When a source callback throws an unexpected error, the connector's log now names the error and the lines that threw it. It leaves out the message, which can hold a token or private data. Throw a `ConnectorError` to tell operators why.
