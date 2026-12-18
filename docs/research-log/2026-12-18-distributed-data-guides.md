---
date: 2026-12-18
---

# Distributed data guides

The [reader map](../../npm/site/src/content/docs/data/index.mdx) covers the path
from running one coverage suite to refreshing a federated view. Linux checkout
at `3c728497`, local changes in this PR, Rust 1.97, Python 3.12.14, Node
24.22.3, OpenSSL 3.5.7 and Chromium 156. The source CLI reports 0.14.0.
It includes changes after the 0.14 version commit. The release check used
the published 0.13.0 CLI from the local site inventory. The five outstanding
minor changesets put the complete path in Next until 0.15 and Runner are
available. The [observation guide](../../npm/site/src/content/docs/operators/observations.md)
remains available separately.

## Coverage by decision

| Priority | What readers can now check |
| --- | --- |
| P0 | Locate a trust boundary and choose between sharing a measurement, private cache, full export or derived result. |
| P1 | Change coverage, lint and SQL inputs, compare query counts and predict a dependency change. |
| P2 | Look up packet and dataset profiles, required fields, limits, CLI options, cache policies, worker messages, signatures, reuse keys and mixed-version behavior. |
| P3 | Move from local jobs to disconnected replay, a private worker or multiple publishers. Diagnose refusals, refresh, rotate keys and recover permission publication. |
| P4 | Reproduce query counts, a failed relay, a federated replay, cached denials and a sparse server edit with local fixtures. |
| P5 | Check the CLI catalog against the reader paths, run examples for each edition and compare the browser output to the measured result. |

The [Rust pilot](../../examples/evidence-replay), [topology trials](../../experiments/evidence-contract)
and [independent readers](../../experiments/evidence-contract/compatibility)
explain why the controller owns freshness and completeness. The guide
distinguishes these experiments from the observation profile in #721,
assessment replay in #726, private checkpoints in #738 and portable data
in #741. The recipes extend that path through planning (#743), origins
(#744), scoped trust (#745), derivation (#746) and dispatch (#748).

## Reproduction

Run from the trusted checkout root. Put the matching source CLI and
connectors on the path. The exercises use temporary files. The last
command needs loopback access.

```bash
python3 -B examples/portable-observations/smoke.py -v
python3 -B examples/portable-observations/federation.py
python3 -B examples/portable-datasets/demo.py -v
python3 -B examples/input-workers/lab.py all --consumers 5
python3 -B examples/input-workers/sign.py
python3 -B examples/input-workers/refresh.py
```

- Five observation checks passed with both the released and source CLIs.
  The federation test and six dataset cases passed on source. The two
  workspace walkthrough reproduced `gold service:db`, a missing assessment
  for `project:api` bound to the root digest and `silver native` after
  reading the SQLite store. Restricted text stayed out of the public view.
  The packet round trip preserved both files byte for byte.
- In [the lab](../../examples/input-workers/lab.py) the SQLite trace callback
  counted five inventory queries with live collection and one with a shared
  slot. All scores agreed. An invalid reply and retry cost two reads. The
  billing and root scores for the same ID remained distinct after replay.
  These counts exclude revision reads, staging I/O, CPU time and latency.
- With the origin empty, the reader rejected the wrong reader, missing
  forwarding route, unauthorized field and revoked key. A fresh signature
  with the rotated key succeeded. In the server exercise both processes
  returned matching service fields and cards before and after the write.
  The candidate reused 3/3 mappings, 1/3 computations and 1/3 local outputs.
- Repeated the export and comparison blocks in [the snapshot guide](../../npm/site/src/content/docs/data/snapshots.md)
  with an earlier planner build as the reader and again as the producer.
  Both directions accepted the fixture and refused the wrong revision
  with exit 2. The earlier build also replayed a current delegated in-image
  export and refused a remote push source without a store. This retained
  development binary reports 0.13.0 and has SHA-256
  `44023725a32a27aa83c71ec4fd9d19fe98d5f6f488052c8721221504f74f871e`.
  The released 0.13 CLI predates datasets.
- The reviewers exercised Bash blocks in order, including five Runner
  kinds, two cache reads and the SQL export after disconnecting the
  database. The transfer workflow passed actionlint. Local stand-ins
  supplied GitHub artifact transfer, S3 and the scheduler. The twelve
  `dataset_remote` transport tests used loopback. No hosted endpoint,
  deployed Postgres cluster or external identity provider participated.

## Review and render

Independent agent reviews covered developer setup, data engineering,
platform operations and enterprise trust. They caught a misleading promise
about changing portal definitions, the difference between store reads and
report collection, the need for positive verification logs and the risk
of reusing stale permission publication on a shared store. The recovery
guide now requires a cold full publication on an approved new version
and real permission checks after a suspected incorrect publication.
These were scenario reviews, without human usability sessions.

The Linux Pages path runs [the guide checks](../../npm/site/scripts/data-guides.test.mjs)
with `SEIKIKA_BIN` set to the checkout binary and `SEIKIKA_STABLE_BIN` resolved
from release inventory. Checked `pnpm docs:build`, the release boundary, local
links and fragments on all 18 pages. Inspected the simulator at 390 and
1280 pixels and checked focus on links and available copy controls across
those pages. The [browser suite](../../npm/report-ui/scripts/docs-simulators.mjs)
exercises keyboard selection and axe-core in both themes. The [maintenance
rules](../design/site-standards.md#data-guides) describe what remains manual.

## Editorial review of the collection

Four independent agents read all 18 guides at `bd51f21e` before editing.
A fifth agent reconciled the reviews, then checked the revised guides.
They covered different risks.

| Review | Finding | Editorial decision |
| --- | --- | --- |
| Developmental | A reader looking for the five-report comparison had to finish an unrelated file exercise first. | Start with SQLite immediately after setup. Keep coverage, lint and other handoffs as independent exercises. |
| Copy | “Signed grants” confused the publisher's proof with the reader's policy. | The publisher signs an attestation. The reader sets grants and checks revocations on every read. |
| Visual | All seven fixed-width diagrams required sideways scrolling at 390 pixels. The accessibility tree omitted report decisions. | Use ordered steps, nested lists and narrow comparisons. Give the simulator a table with report and column headers and a static example. |
| First-time reader | Copying every connector from a preview blocked the plan. Two failed commands could create matching empty files. | Select only eligible sources. Stop on failure and check an actual score before comparing files. |
| Managing editor | The SQL handoff skipped setup. A failed S3 upload could let the job continue to publish its pin. | Start with worker setup. Require both uploads to succeed before releasing a digest. |

### Checks after editing

- Ran the changed Bash blocks in the order shown. In the Payments example,
  listing both reserved connectors alongside `inventory` blocked the plan
  with exit 2. Listing only `inventory` produced a valid preview. Removing
  the plan stopped both local and worker comparisons with exit 2. The
  successful Runner comparison checked the `source-declared` rule for
  `service:payments-api` before comparing the two reports.
- Passed the workflow through actionlint and ran the producer and reader
  shell steps with a local transfer. With a local AWS CLI stand-in, forced
  each upload to fail separately. Neither failure released a digest.
  A successful transfer gave `reused` with the producer's manifest digest.
- Repeated both directions of the two-build exercise. Both gave
  `gold service:db`, one missing assessment for `project:api` and exit 2
  for a changed state. The local server edit returned input version 2.
  Its verification entry for version 2 showed both flags false.
- The browser check initially found zero accessible SQL query cells.
  It now reads the per-report decisions for all nine policy and cache
  combinations. With JavaScript disabled the three controls stay disabled
  and the default query and reuse rows remain readable.
- Checked keyboard focus and layout in Chromium at 320, 390 and 1280 CSS
  pixels across all 18 pages. Compared rendered heading targets with the
  previous build and followed local links and fragments. These checks
  inspect the browser accessibility tree. They do not measure a person's
  experience with a screen reader.
