---
date: 2026-12-05
---

# The Singer adapter, hermetic and against tap-csv

`crates/seikika-connector-singer` was built from [design/connector-adapters.md](../design/connector-adapters.md)
§3 by a separate agent, and reviewed and integrated in this session. Conclusion: the adapter keeps
the snapshot and cursor rules of §2.4 against every transcript and fault the tests inject, and
against a published Singer SDK tap, MeltanoLabs `tap-csv`, including a cancel mid-read.

| Check | Result |
|---|---|
| `cargo test -p seikika-connector-singer` | 34 pass: 23 golden transcripts (one test) and the translator's property tests, the conformance kit against a replay tap, and fault injection with a shell tap (non-zero exits, signals, a SIGTERM handler that writes state, malformed lines, a tap that ignores SIGTERM, a tap that closes stdout and leaves a child running, and a canary secret that must not reach stdout or stderr) |
| `scripts/singer-acceptance.sh` | The conformance kit passes 12 of 12 on `examples/singer`, and a live `seikika report` through the adapter scores the same as the committed fixture |
| `seikika skills check` on the three `connectors/singer/` pages; the site build and the connector-guide journey from `npm/report-ui/scripts/smoke.mjs` | Gold; every connector crate, Argo CD and Singer included, reached from the directory |

**A published tap (2026-12-06).** The user then allowed installing MeltanoLabs `tap-csv` at
`c38030a` (tap-csv 1.2.0, Singer SDK 0.54.9) into a scratch virtualenv from GitHub.

| Check | Result |
|---|---|
| `tap-csv --discover` and a read of `examples/singer/tap/services.csv` | Committed as `examples/singer/tap/catalog.json` and `services.ndjson`, and as golden case 23. The SDK sends `ACTIVATE_VERSION` once, before the records, with a version in seconds, and an empty bookmark for a full-table stream. No local path appears in either |
| `SINGER_TAP=…/tap-csv scripts/singer-acceptance.sh` | The conformance kit passes 12 of 12; the live read scores as the fixture does (checkout and search silver, mailer none) |
| The adapter's resync over the tap | Three records, `snapshot_complete` after the clean exit, the stream's cursor; the records equal the committed fixture byte for byte (it was written before the tap ran) |
| A cancel 4 s into a 2,000,000-row file (82 MB) | `cancelled` after 174,016 records, with no `snapshot_complete` and no cursor; no `tap-csv` process left |

CI still runs the replay tap: installing the tap there would add an unpinned Python dependency
tree to the pipeline. Phase P0's Airbyte transcript and the L5 run with `tap-postgres` (50,000 rows,
a resync that deletes removed rows) remain open.

An independent review before the commit found four bugs, each fixed with a test. A cancel while
the adapter waited for a tap to exit after it closed stdout killed only the tap's leader, so a
child it started survived, and with no deadline the wait never ended; the adapter now keeps the
process in its handle until it is reaped, and fails a tap that does not exit within 30 seconds of
closing stdout. Integer keys beyond 64 bits, which `serde_json` reads as floats, could share an
ID; they are now set aside. An `ACTIVATE_VERSION` without a version could close a snapshot; it now
keeps it open. A multi-line secret, such as a PEM key, escaped the line-by-line redaction of the
tap's stderr; each of its lines is now masked, as is the `\uXXXX` form Python writes.

The adapter's departures from the plan are listed in connector-adapters.md §8.1. One needed a
standards change: `maintainer-connector`'s `reports-missing-ids` assumed every connector refreshes
by ID. The workspace connector now reports `refreshesByIds` (an `"external_ids"` string outside
comments and tests), and the rule exempts a connector without one; a scan-only fixture tests it.
