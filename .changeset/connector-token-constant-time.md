---
"seikika": patch
---

The server checks a connector's bearer token in constant time. It compares SHA-256 digests of the presented token and of every token in `SEIKIKA_CONNECTOR_TOKENS`, with no early return, so the response time no longer says how much of a token matched, how long the configured token is, or which entry matched. `SEIKIKA_CONNECTOR_TOKENS` keeps its `name=token` format.
