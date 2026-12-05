---
date: 2026-12-05
---

# The Singer adapter, hermetic only

`crates/seikika-connector-singer` was built from [design/connector-adapters.md](../design/connector-adapters.md)
§3 by a separate agent, and reviewed and integrated in this session. Conclusion: the adapter keeps
the snapshot and cursor rules of §2.4 against every transcript and fault the tests inject, but it
has not read a published tap's output yet.

| Check | Result |
|---|---|
| `cargo test -p seikika-connector-singer` | 34 pass: 22 golden transcripts and the translator's property tests, the conformance kit against a replay tap, and fault injection with a shell tap (non-zero exits, signals, a SIGTERM handler that writes state, malformed lines, a tap that ignores SIGTERM, a tap that closes stdout and leaves a child running, and a canary secret that must not reach stdout or stderr) |
| `scripts/singer-acceptance.sh` | The conformance kit passes 12 of 12 on `examples/singer`, and a live `seikika report` through the adapter scores the same as the committed fixture |
| `seikika skills check` on the three `connectors/singer/` pages; the site build and the connector-guide journey from `npm/report-ui/scripts/smoke.mjs` | Gold; every connector crate, Argo CD and Singer included, reached from the directory |

**Not verified hands-on:** installing MeltanoLabs `tap-csv` at `c38030a` into a scratch virtualenv
was refused by this session's permission policy, as running `airbyte-cdk` was before. So
`examples/singer/tap/services.ndjson` and the fixture were written in the message shape a CSV tap
sends, not captured from one, and phase P0 and the L5 run with `tap-postgres` remain open. Set
`SINGER_TAP` to a real tap to run the acceptance script against it.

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
