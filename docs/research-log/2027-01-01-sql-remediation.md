---
date: 2027-01-01
---

# Retest the compact CLI after independent review

Use this entry with the [original findings](2027-01-01-sql-independent-review.md)
and the [promotion procedure](../design/sql-readiness.md#decide-whether-to-promote).
The trial covers the maintainer and operator workflows. Keep existing jobs
authoritative until their decisions match on representative inputs.

## Repeat the failures

From the repository root on Linux x86-64, use Rust 1.97 and Node 24.
Follow the [packaging procedure](../../experiments/sql-adoption/README.md#decide-what-to-install)
with the published 0.22.0 GNU executable. The harness verifies its digest.
A passing constant rule cannot expose a missing dependency. Run the negative
controls before accepting a timing comparison.

| Earlier failure | Required observation on each candidate engine |
| --- | --- |
| Nested child scan in a global aggregate with a false outer predicate | Deny missing grants even if the outer input is empty |
| Nested count over the reference catalog | Return a failed decision when records exist |
| Numeric and quoted zero against a service tier | Both forms fail for the unowned production repository |
| Integer source compared with text | 15 fails the less-than-five test and 1 passes |
| Text cast to an integer count | Reject corrupt counts, pass zero and fail two |
| Failed checks read by a downstream standard | All six standard names match and two failures remain visible |

The [contract suite](../../crates/seikika-cli/tests/sql.rs) and
[packaging comparison](../../benchmark/sql-packaging.mts) exercise these
cases. Use distinct capture names per variant. Capture files reject
overwrites, so a shared filename makes the second arm fail before replay.
All 14 controls passed on standard SQLite, complete SQLite and complete
DataFusion. The complete executable also passed seven core tests and 34
integration tests on each engine. The [paired benchmark](../../crates/seikika-cli/examples/sql_benchmark.rs)
now requests each engine explicitly and verifies the engine metadata
on current binaries.

## Compare local processes with 0.22

The [measurements](../../benchmark/sql-compact-retest.json) retain digests,
every timed sample and the first concurrent window. The first staging build ran
on a four-CPU Linux host. Each serial cell is a median of 48 launches in
milliseconds. Each load cell uses the CLI event duration across 800 calls.
The complete executable supports both engine choices.

| Workload | 0.22 | Standard | Complete SQLite | Complete DataFusion |
| --- | ---: | ---: | ---: | ---: |
| First query | 16.85 | 12.17 | 13.22 | 13.94 |
| Replay | 13.57 | 10.23 | 10.93 | 12.57 |
| Four processes | 167.42 | 173.23 | 177.78 | 181.01 |
| One batch | 43.14 | 41.39 | 40.53 | 44.25 |
| Four callers, median | 39.95 | 37.47 | 38.23 | 47.10 |
| Four callers, p95 | 78.84 | 63.14 | 66.18 | 83.52 |
| Windows exceeding both loss thresholds | 0 | 2 | 3 | 5 |

None reached six losses. Complete DataFusion's median under pressure
increased 17.9%. Recheck this arm on the intended runner. The lightweight,
standard and complete executables weighed 8,598,760, 54,336,912 and
87,351,032 bytes. The standard download rehearsal used 14,903,344 bytes
of a 15,000,000-byte budget. Verify the published archive separately.

### Repeat with the final portal assets

After the builds, coverage and lint jobs exited, repeat on the same host.
The final standard executable is **54,346,128 bytes**, down 66.8% from
163,511,304. Complete is 87,355,640 bytes. Lite has no portal assets and
remains at 8,598,760 bytes. The standard archive is **14,908,148 bytes**,
91,852 bytes below the ceiling. The staged executable and the measured
standard executable have the same SHA-256 digest.

| Workload | 0.22 | Standard | Complete SQLite | Complete DataFusion |
| --- | ---: | ---: | ---: | ---: |
| First query (ms) | 14.34 | 8.97 | 10.52 | 11.38 |
| Replay (ms) | 13.46 | 8.36 | 9.95 | 10.89 |
| Four processes (ms) | 167.55 | 148.39 | 154.27 | 164.63 |
| One batch (ms) | 42.01 | 39.47 | 42.03 | 44.06 |
| Four callers, median (ms) | 39.40 | 38.58 | 37.98 | 45.31 |
| Four callers, p95 (ms) | 67.44 | 65.75 | 62.78 | 75.10 |
| Windows exceeding both loss thresholds | 0 | 3 | 3 | 5 |

The final run preserved 72 commands, 28 tools and 438 arguments in the
compatibility check. All 3,200 concurrent calls returned the expected
answers. The two complete engine selections also passed the paired Rust
benchmark. Median peak memory on its startup case was 30,642 KiB for
SQLite and 44,154 KiB for DataFusion.

Keep throughput-sensitive DataFusion jobs pinned to 0.22. The final
complete DataFusion p95 rose 11.4% and its median rose 15.0%. Five losses
out of eight occurred in both runs. A separate diagnostic repeated the
same batch in nine rotating rounds of four callers with ten calls each.
Median acquisition time was 34.82 ms on 0.22 and 38.52 ms on complete
DataFusion. Planning took 5.72 and 5.57 ms respectively. Acquisition is
the largest measured stage. That comparison alone cannot attribute the
difference to a particular function. The earlier [compiler trial](2027-01-01-sql-size.md#test-a-faster-compiler-profile-for-datafusion)
added 11 MB for less than 1% wall time improvement.

## Check staging access

The [staging receipt](../../benchmark/sql-023-stage-thin.json) identifies the
standard SQLite executable and Cloudflare image used for the final trial.
This build includes the portal navigation fixes. Run the
[fixture protocol](../../examples/cloudflare-containers/sql-staging/README.md)
with two separate bearer scopes. The restricted view returned two subjects
and the full view five. Both retired credentials returned 401. The denial,
offline replay and two-child checks passed.

The reader and full first requests took 2,666 and 3,323 ms. Two clients
completed 100 warm checks in 16.086 seconds with zero failures. Median
latency was 216 ms, p95 was 651 ms and the maximum was 839 ms. Peak memory
was 226,975,744 bytes. The previous staging run before the last navigation
edits took 12.026 seconds with 497 ms p95. Both met the preregistered
limits. These figures describe
this fixture and these Workers. Recheck capacity with the intended workload
and grants before switching a production job.

## Check the developer workflow

The candidate and published 0.22.0 both passed 290 assertions across 37
package portals. The portal reviewer repeated 50 page reviews at desktop
and phone widths. All ten earlier failures were closed. Of the 50 reviews,
37 passed and 13 need more evidence. A local portal without the relevant
history or authorization data cannot establish those workflows.

The release comparison checks command and tool availability. The
[independent operator study](../../experiments/sql-adoption/README.md#compare-operator-work)
still needs fresh participants. Preserve that distinction when describing
migration costs.

I exercised the [CLI reference filter](../../npm/site/src/components/CliReference.vue)
against the 72-command inventory in Chromium at 390 and 1,280 pixels.
The tests checked visible results, the live count, an empty search result
and reset. Rebuilding the complete simulator site still needs the
WebAssembly toolchain.

The [Lighthouse fixture](../../examples/catalog-ui-extensions/performance/LIGHTHOUSE.md)
checked authenticated search only. The old selector waited for a desktop
grid even on the compact table. The updated assertion requires a visible
entity link in the results region. On the idle host, five runs each with
Chrome 156.0.8078.79 and Lighthouse 13.9.1 gave performance medians of
67 on 0.22 and 74 on standard. **Both missed the 90 target.** Median
largest contentful paint was 4.96 and 4.81 seconds, respectively. Both
scored 100 on accessibility, best practices and SEO. Runs during compilation
scored 68 and 58 for performance. The measurements include both series.
Run the extension-enabled reference suite on the designated runner before
approving the browser experience.

## Compare dependency evidence

Run the [security monitoring workflow](../../.github/workflows/security-monitoring.yml)
against all maintained locks and repeat the offline RustSec scan using
the pin in [ci-tools.sh](../../scripts/ci-tools.sh). The pinned scan had
no unexplained finding under the existing five exclusions. Live OSV
identified four affected packages in the isolated Lighthouse lock.
Updating the example to Lighthouse 13.9.1 and Puppeteer Core 26.3.0
removed the affected glob chain and upgraded ws to 8.23.4. Both scans
returned empty results after the update. No exclusion was added.
This local comparison still needs the [release owner's review](../design/security-operations.md#release-security-evidence)
against the exact shipped locks and matching CI run.

## Account for the assessment queue

At `d341ba64` I matched the original missing subjects against the results
from `seikika assess check` in each portal. All 226 had judgments at that
revision. The
[recurring set](#keep-the-release-audit-separate-from-recurring-review) below is smaller.

| Previously missing | Pass | Fail | Unsure | Total |
| --- | ---: | ---: | ---: | ---: |
| Maintainer | 170 | 5 | 41 | 216 |
| Benchmark claim fit | 9 | 1 | 0 | 10 |

Of the uncertain judgments, 14 concern shell scripts, 13 need populated
portal states, 11 need package evidence, two concern security tests and
one concerns a scorecard. The six failures need separate decisions.

- The [surface API](../../.seikika/assessments/crate-design/crate/seikika-surface.yaml)
  exposes framework types. Introduce a compatible adapter before migrating callers.
- [Infrastructure](../../.seikika/assessments/maintainer-package-contract-review/package/packages/infrastructure.yaml),
  [meta-scoring](../../.seikika/assessments/maintainer-package-contract-review/package/packages/meta-scoring.yaml),
  [Open Code Review](../../.seikika/assessments/maintainer-package-contract-review/package/packages/open-code-review.yaml)
  and [Storybook](../../.seikika/assessments/maintainer-package-contract-review/package/packages/storybook.yaml)
  allow weaker overrides. Test stricter policies against existing consumers
  before making a breaking change. The Open Code Review fixture itself
  exercises a higher minimum language size.
- The [professional-use study](../../.seikika/author-benchmark/assessments/benchmark-claim-fit/proposal/professional-use.yaml)
  requires a balanced rerun. Its historical comparison remains inconclusive.

### Keep the release audit separate from recurring review

The full audit at `d341ba64` covered 381 assessments, including 226 gaps.
It recorded 251 passes, 89 failures and 41 uncertain results. Keeping all
of them active failed two [review-cost rules](../design/standards-graph.md).
A refresh cost 1,813 judgments against 1,000. The 76 local scorecard
reviews alone cost 456 against 400.

The [dated inventory](../../benchmark/sql-023-assessments/SHA256SUMS)
preserves 163 of the new assessments at that revision. It includes 67
shell reviews, 43 page reviews, 33 package reviews and 20 scorecard
reviews. These contain 124 passes and 39 uncertain results. All 89
failures stay active. The recurring set keeps all preexisting reviews,
the release budget script and its tests, the release security scorecard
and the four package reviews linked above. That leaves 978 local
judgments, including 336 for local scorecards. Imported reviews have a
separate allowance.

To verify the snapshot, run the following from the checkout root.

```sh
(cd benchmark/sql-023-assessments && sha256sum --check --strict --quiet SHA256SUMS)
```

CI checks the inventory and digests. Consult the source at `d341ba64` for
the cited lines. These records describe that audit only. They provide no
current verdict for an edited subject. Expect the active portal to list
subjects with only historical evidence as missing. Before relying on one,
run a new brief against its current source and check the refresh budget
before enrolling it for recurring review.

A fresh assessment can still fail. Inspect each portal with
`seikika assess findings` before relying on a positive claim. The
[CI review](../../.seikika/adequacy/README.md) still requires a hosted
run proving that a violation blocks the matching revision.
