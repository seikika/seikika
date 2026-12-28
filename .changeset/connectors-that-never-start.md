---
"seikika": minor
---

`/metrics` has `seikika_connector_never_read`, which is 1 until a first read of a kind has ended, and `ops/alerts` has a rule for it. A connector that does not start, for example because a secret is missing, showed in no metric.

The server's log says when `records` lists a kind that the connector does not offer to read, such as a misspelled one.
