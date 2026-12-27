---
id: D01M8VRYSQN2FXT38V61ZXJZSGP
decided: 2026-12-02T16:26:00Z
---

# A record's observation time travels in the envelope

## Decision Outcome

A connector puts the time it read the source in the record message's `observed_at`
(RFC 3339), not in `data`. The connector SDK's `record_observed` sets it. The input store
keeps it beside the data, and a mapping reads it as `observedAt`, a string or null. Reading
an unchanged source twice then yields identical `data`.

The Grafana and Cloudflare connectors had put the current Unix second in `data.observedAt`.
The conformance check "refresh is idempotent" compares `data` across two refreshes in a
row, so it failed whenever the two reads fell on either side of a second boundary. The
envelope field already existed in the message schema and the `raw_records` table but
mappings could not read it.

The service catalog package now builds each observation from the record's fields plus
`observedAt`, and its runtime card parses the RFC 3339 time. Evidence formats that carry
their own observation time as data, such as the SRE drill records, are unchanged: that time
is a fact about the source, not about the read.

## More Information

See [connector control](../design/connector-control.md) and the [v1 spec](../v1-spec.md) derivation stages.
