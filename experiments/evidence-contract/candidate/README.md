# Can another workflow reproduce a coverage decision?

The maintainer lab tests the [proposed observation contract](../../../docs/design/evidence-contract.md)
from one repository to a read-only consumer. The box carries small records
between jobs. The existing collectors and policies remain authoritative.
This experiment creates no public flag, SDK, hosted import or deletion right.

## Run the checks

Use the [lab setup](../README.md) at the checkout root. The candidate requires
Node 24.4 or newer within the Node 24 series, Python 3.11 or newer, and Go.
Run the first three commands to isolate the new checks. The full rehearsal
includes them and writes the independently scorable portal.

```bash
node --test experiments/evidence-contract/candidate/*.test.mjs
python3 -B experiments/evidence-contract/candidate/handoff_test.py
node experiments/evidence-contract/candidate/conformance.mjs

work=$(mktemp -d)
mise run rehearse:evidence "$work/report"
target/debug/seikika report "$work/report/portal" --fixtures --all
```

Check `trial:observation-interoperability` and open the typed observation
table in `index.html`. Each pairing should exchange six offline examples.
The [measured example](../../../examples/evidence-replay/README.md) adds six
Rust crate observations without starting any additional coverage runs.
The offline report precedes the optional cross-workflow check.

## Review the experiment

1. **Interpretation.** Two independent implementers received the same
   [profile](profile.md). The [Go](client.go) and [Python](client.py) programs
   produce and read the same bytes. The [driver](conformance.mjs) checks
   every pairing and 88 invalid requests per codec. Older readers must
   refuse the new records and recover on the next compatible record.
   Findings without a completeness claim cannot establish a clean scan.
   These are schema versions in one repository and release process.
2. **Provenance.** The CI capture step binds the original task, attempt,
   time, subject, revision, native digests, procedure and reported summaries
   through a separate job output. A second [LCOV reader](measurement.mjs)
   checks the Python collector's percentage, uncovered count and exact
   missed line ranges. The pin covers the reported summaries. The file
   count and exact hit and total counts come from the second reader and
   travel under the artifact digest. Both rely on the trusted checkout.
3. **Retention.** A [temporary archive](retention.mjs) exercises consent,
   reader and scope checks, byte verification, replay, withdrawal and
   expiry. It reprocesses the secrets crate's trace in the measured run.
   File removal covers only the archive's own copy. Authenticated labels,
   the clock and temporary directory are trusted. Source copies, crash
   cleanup, backups, secure media erasure and derived records remain open.

## Opt in on a pull request

Include the literal marker `[observation-shadow]` in the body when opening
a same-repository pull request. For an existing PR, add it before the next
push. A body edit by itself starts neither workflow. Forks, main pushes,
scheduled runs and release dispatches do not participate.

- The [CI job](../../../.github/workflows/ci.yml) uploads six Go-encoded
  coverage packets. [Pages](../../../.github/workflows/pages.yml) independently
  collects its usual report and exports only six sets of numeric summaries,
  crate IDs, rule outcomes and levels. The two files have one-day artifact
  retention. No raw LCOV, native paths, logs, private keys or full reports
  belong in either artifact. Digests and identifiers can still correlate runs.
- A separate CI job, **observation-shadow**, uses read-only Actions access
  to find the Pages run. The [handoff](handoff.py) checks repository and PR,
  head, base, merge commit, producer job, workflow, run and each producer's
  attempt. It verifies both archive digests, sizes, single filenames and
  contents in memory. The two attempts can differ after a rerun.
- The [consumer](shadow.mjs) reads the packets with Python, checks the capture
  pin and freshness, and compares both numeric values, both rule outcomes and
  the level for every crate with the [live export](live.mjs). A percentage
  rounded to 100 can still have uncovered lines. The count controls silver.

Look for the **observation-shadow** job summary showing six matches. Missing
or ambiguous Pages runs and artifacts marked expired or older than two
hours are inconclusive. A skipped step grants no evidence. Stale individual
observations, malformed data, verification errors, failed API requests
and disagreement fail the opted-in check. Inspect both run identities and
repeat on a fresh matching checkout. Pages may still be testing the site
after uploading results. Check its final status too.

Removing the two upload paths, comparison job and selector entry together
retires the remote trial. The existing same-job reuse is independent. The
[research record](../../../docs/research-log/2026-12-17-typed-observation-candidate.md)
lists remaining limitations.
