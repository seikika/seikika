---
date: 2026-12-26
---

# Alert rules against a portal that is broken on purpose

`ops/alerts` had two rules, both marked as stubs. The monitoring guide named more questions than the
rules answered. This round wrote the missing rules, tested them with recorded series, and then ran
them against a real portal while its dependencies were taken away.

**Setup:** one debug build of the portal with Postgres 16 and OpenFGA 1.22.1, a source that answers
like Backstage, 20 reads and 1 change a second, and Prometheus 3.8.1 with a scrape every 2 s. Every
duration in the rules was divided by ten, so 5 minutes became 30 s. Times below are from that run and
say nothing about how soon the real rules fire. Each fault was tried once.

| Fault | Alerts that fired | Requests |
|---|---|---|
| None, 75 s | None | All answered |
| Source stopped for 110 s | `SeikikaSourceFails`, later `SeikikaSourceStale` | All answered |
| Synchronous standby away for 100 s | `SeikikaSnapshotLagHigh`, and after the fix below `SeikikaRequestsFail` | No read failed |
| Postgres stopped for 80 s | `SeikikaRequestsFail`, `SeikikaReadsSlow` | Reads and changes got 503 |
| Portal stopped | `SeikikaMetricsMissing` | None answered |

Every alert ended after its fault did, except the last one, where the run ended with the portal stopped. `SeikikaPublicationFails` and `SeikikaDatabaseConnectionsFull`
did not fire in this run. Only recorded series show that they can.

## What the runs found

- **The message of an alert was wrong.** `promtool test rules` showed 5,000% failed requests, because
  the expression returned the count instead of the share.
- **A source that was never read had no signal.** `seikika_connector_lag_seconds` starts with the first
  successful read. `seikika_connector_failed_reads` now counts from the first try, and
  `seikika_connector_freshness_seconds` says which kinds are meant to be read again.
- **Changes got no answer within 60 s while the standby was away.** On an instance that leads the
  connectors, a change waited behind the renewal of the lease, which Postgres held back without a limit.
  Earlier runs with three instances did not show it. In a separate run with the standby away, none of 12
  senders heard within 90 s before the fix, and all 12 within 27 s after it. In the repeated alert run
  all 80 changes got a 503 within the 60 s that the sender waits.
- **Nothing recorded those requests.** A request was measured when it was answered, so one whose sender
  had left was missing. It now counts with status 499.
- **Two guides asked for a restart that is not needed.** A portal that starts while its source is down
  reads it again after 10 s, 20 s and so on, up to 10 minutes. The catalog arrived within 5 s of the
  source's return in one run. The latest release, 0.19.0, does need the restart.

## The tool

CI runs `promtool` 3.17.0 from Prometheus's release archive, pinned by its SHA-256 digest. Prometheus is
published under the Apache License 2.0, which allows this use. It runs only in CI and is not shipped.

## Not covered

No run lasted long enough to use the real durations. The thresholds come from judgment, not from a
portal in production. A connector process that never starts has neither lag nor failed reads.
