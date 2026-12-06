---
date: 2026-11-20
commit: 64acb34df4
---

# Durable schema

**Checked:** Durable schema (`experiments/durable-schema`, Postgres 16.15)

DBOS-compatible subset: duplicate idempotency key rejected, step replay returns the stored output, a dead instance's workflow is recovered, a signal is consumed once
