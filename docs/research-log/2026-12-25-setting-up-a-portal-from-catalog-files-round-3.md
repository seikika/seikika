---
date: 2026-12-25
---

# Setting up a portal from catalog files, round 3

**Setup.** Ten fresh agents set up a portal over 48 entities, five with Seikika at `ede975c7`, where `seikika init` reads catalog
files, and five with Backstage 1.58.0. All ten passed. Seikika lost on tokens and tool calls. Time was inconclusive, with
Seikika's median lower. [Results](../../experiments/setup-ab-3/RESULTS.md) ·
[adjudication](../../experiments/setup-ab-3/ADJUDICATION.md)

**Checked by script before the freeze**, on Postgres 16:

- Seikika's guide as written, with this machine's paths: 48 records and a running portal. The grader's edits showed after 3 seconds.
- Backstage's guide as written, with this machine's paths: ready 5 seconds after the start. With `processingInterval` at 10 seconds, a new
  file showed after 6 to 10 seconds, an edit after 12, and a removal after 22 to 42.

**Found on the way:** `GET /v1/entities/component:default/NAME` answers 404, because the slash must be encoded. The host log missed four commands of 20 to 70
seconds, for a reason we have not found.

**Checked by hand after the round**, on a new portal over `examples/backstage-files` with Postgres 16: `init` without `--admin` lists people and groups,
the guide's request prints each ID and owner, a plain slash gives 404 with the corrected address, and that address gives 200.
