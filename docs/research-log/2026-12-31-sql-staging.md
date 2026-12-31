---
date: 2026-12-31
---

# SQL staging


I tested the maintainer CLI and two operator staging roles using public
fixtures. The [rollout procedure](../design/sql-readiness.md) covers
promotion. These observations cover the specific binaries, credentials,
fixtures, limits and measurement windows below.

## What to improve first

I compared all four workloads in the
[previous release run](../../benchmark/sql-release.json). Fresh-process
startup and the keyed lookup had the largest relative time penalties.
The workspace join had the largest absolute increase in process memory.
The catalog join also used more memory than SQLite. The batch comparison
already favored sharing one snapshot across a report.

- I separated SQL argument parsing from construction of the entire CLI
  command tree. Both entry points use the same command definition. The
  tests compare help and usage errors through both parsers.
- The session installs the permitted functions and registers referenced
  tables. Planning still precedes any provider read. A services view also
  needs the catalog entity table. A single partition avoids repartitioning
  bounded, single-partition inputs. This choice needs another look for
  larger or partitioned providers.
- An ordinary Git scan builds Arrow batches directly from NUL-separated
  paths. Joins and later reads share the buffers. Captures retain the v1
  row format. The input metric counts rows even when the JSON table is
  empty. The tests include an embedded newline and a batch boundary.
- I kept the public benchmark tasks, controls and sample counts unchanged.
  Cargo used the release profile, one code generation unit and thin LTO
  with Rust 1.97.0 on Linux x86-64. The host had four CPUs and 16 GiB.
  The stored SQLite and previous DataFusion release hashes matched the
  previous run. Their sources were d0ca13b0 and 189d6927 respectively.

## Checkout and dependency checks

- The CLI binary suite passed 172 tests. All 21 SQL integration tests
  passed. Six neighboring targets passed 58 tests. A nested-portal test
  needed an isolated temporary directory under shared memory because the
  workspace parent itself has Git metadata. The SQL portal passed 16
  fixture expectations. The healthy gate passed. Partial, broken and
  missing subjects each exited 1.
- The full maintainer report started a second instrumented Rust build with
  less than 2 GiB free. I stopped it and ran the local profile from
  mise.toml. It reported 1,076 repository findings, including existing
  function length, complexity and review freshness findings for the CLI.
  The local profile omits coverage and other CI jobs. I have no full
  repository ratchet or CI result from this run.
- The offline OSV scan of Cargo.lock used the checkout's RustSec snapshot
  and policy. It filtered five unmaintained dependency notices. No
  unfiltered findings remained. The initial npm audit reported three
  affected nodes in one development chain. The two advisories were
  [GHSA-rx28-c24h-x234](https://github.com/advisories/GHSA-rx28-c24h-x234)
  and [GHSA-w7p6-25gg-jppr](https://github.com/advisories/GHSA-w7p6-25gg-jppr).
  I kept Wrangler 4.171.0, overrode Miniflare's exact ws pin to MIT-licensed
  8.23.4 and reinstalled from the lockfile. The new npm audit returned zero
  findings. The deployment tool stays outside the container.
- The [staging example](../../examples/cloudflare-containers/sql-staging/README.md)
  uses JavaScript for the Workers API, the existing Node environment and
  the HTTPS test client. The server runs the same Rust executable as the
  CLI trials. It uses built-in Node modules. The Node image is pinned by
  digest. No new Rust crates or direct npm dependencies were needed.

## Staging controls

I checked that both Worker names were unused. The previous DataFusion
release ran first as a rollback control. Its first check on the final
fixture server took 6,589 ms. In the two-caller window all 100 warm
checks passed. Median latency was 407 ms, the 95th percentile was
587 ms and the maximum was 653 ms. The cgroup peak was 329,613,312
bytes against a 1,073,741,824-byte limit. The local Docker cgroup had
reported the host limit. I excluded it from the deployment assessment.

## Release measurements

I ran the unchanged comparison harness twice per pair. Each workload had
a warmup and eight measured samples per engine, alternating order. I
compared SQLite with the candidate and then the previous DataFusion build
with the candidate. In the second pairing I renamed the two output keys
to match the binaries, preserving the samples. I repeated both comparisons
because some of the first timings varied by several times the median.
All comparisons passed the row, completeness and request controls.

| Query | Previous ms | Candidate ms | Previous MiB | Candidate MiB |
| --- | ---: | ---: | ---: | ---: |
| Start | 19.37 / 18.38 | 10.26 / 10.36 | 52.5 / 52.3 | 51.0 / 51.1 |
| Catalog | 59.89 / 65.76 | 49.57 / 55.09 | 80.3 / 80.2 | 80.1 / 80.1 |
| Workspace | 37.80 / 29.27 | 29.40 / 20.82 | 78.2 / 78.3 | 72.2 / 71.4 |
| Keyed | 22.17 / 22.98 | 12.99 / 13.14 | 60.7 / 60.6 | 56.1 / 56.2 |

Each cell gives the [first](../../benchmark/sql-previous.json) and
[second](../../benchmark/sql-previous-repeat.json) medians. The catalog
memory difference was under 0.4% in both runs. Treat it as inconclusive.
The [SQLite comparison](../../crates/seikika-cli/README.md#after-reducing-sql-startup-work)
includes links to both sets of raw samples. DataFusion used more memory
than SQLite throughout. It took 17–20% longer to select one remote key.
It took 30–43% less time for the workspace join.

I repeated the four-worker trial from the
[previous run](2026-12-31-sql-rollout.md#release-checks). A first pass
overlapped the other harness preparing its inputs and took 1,637 ms.
The [isolated pass](../../benchmark/sql-candidate-load.json) took 1,454 ms.
Both produced all 100 ordered results. Median SQL event duration in the
isolated pass was 37.64 ms. The 95th sorted time was 59.92 ms. The wall
clock includes process creation.

I ran the same six checkout probes against the release. They produced the
same results and input hash as the development CLI. I generated new SQLite
captures for a pass, a mixed ordered pair, an empty query and a zero-budget
GitHub read with a SQL default. I migrated each offline and replayed it.
The rows, observation metadata, snapshot and exit status matched. The last
three exited 1. Every migrated capture named the original digest.

## Review in a fresh consumer

I vendored meta-scoring into a temporary copy of the SQL portal and enabled
package reviews. I skipped seikika-languages for this trial. When the
consumer lived outside the checkout, assess check found the four local
reviews and the report missed them. The default assessment connector
searches paths relative to the checkout. I moved the copy to an unignored
checkout-relative directory and repeated the report. It then read the
reviews. I prepared a dry-run friction report for this difference.

I reviewed the two scorecards, the rollout rubric and the portal. I
clarified the level rationales, changed repairs to name the necessary
input or implementation change and required a fresh decision after grant,
workload or limit changes. I revised both criteria. The probe now covers
the CLI entry point, the Acme fixture files and the staging implementation
as well as the SQL code. The temporary reviews apply to this trial alone.

After the new staging assessment, the fresh consumer reported three
remaining findings. It has no adopted charter, no answered challenge and
no committed history showing follow-through on the earlier capacity
finding. I left the portal review unsure about that history. I did not
extend the parent portal's governance to a new adopter or create feedback
on a team's behalf.

## What ran on Cloudflare

Both Workers served the release with SHA-256
`8f9100ebde7d4bdb5e97bef4ed8a259dd85953ff1d115ad5a84a8c5d5496d91d`.
The registry image digest was
`sha256:9a149ecd72582dbfde591ac22974913f876410b835521a7a5078d2701d19893f`.
The rollback image with the prior binary was
`sha256:b7be75fd434853400e77ec2878ef5873a668ebe32b3528131b0e6efd7794bf35`.
I confirmed 100% staging allocation to each new version and HTTP 401 on
both previous grants. Missing or invalid credentials also returned 401.
Authenticated extra parameters, POST and the internal readiness path
returned 404. The server compared the public reference results and
migration on every check. The first requests took 3,541 ms for the full
view and 15,724 ms for the restricted view.

I used Node 24 with the environment HTTPS proxy and system trust store.
I ran the full reader's load test ten times from 08:19:01 to 08:23:09 UTC
on 2026-12-31. Each window used two callers for 100 warm requests. The
248 seconds include control requests between windows. All 1,000 requests
passed. These are nearest-rank client timings. Peak bytes come from the
container cgroup and can include earlier requests in the same instance.

| Window | Median ms | p95 ms | Maximum ms | Peak bytes |
| ---: | ---: | ---: | ---: | ---: |
| 1 | 349 | 611 | 1305 | 338018304 |
| 2 | 435 | 509 | 530 | 342110208 |
| 3 | 475 | 561 | 1314 | 344399872 |
| 4 | 456 | 511 | 563 | 345288704 |
| 5 | 426 | 524 | 615 | 346058752 |
| 6 | 483 | 540 | 670 | 346779648 |
| 7 | 479 | 514 | 591 | 346779648 |
| 8 | 459 | 517 | 700 | 346779648 |
| 9 | 484 | 786 | 1379 | 346779648 |
| 10 | 478 | 555 | 627 | 346779648 |

I then ran the two-child test. The CLI read both child entity lists and
scorecards in four requests. The full subject set was Checkout, Ledger,
Legacy, Payments and Platform. The restricted set was Checkout and Payments.
Both shared subjects retained separate snapshots. Offline replay returned
the same seven rows. Using the full credential on the restricted origin
produced 401, exit 2 and no partial output. These are staging bearer
credentials on fixed public examples. They say nothing about production
identity mapping or how a real provider filters its rows.

The release CLI also passed all 13 M3 steps with a disposable PostgreSQL
cluster, OpenFGA and a child process supervisor. Both replicas enforced the
change in 2.73 seconds against the 60-second limit. Notification delivery
used local stand-ins. The tool panel suite passed its availability and
credential checks. Supporting connector binaries used the development build.

I also compared the starter with scripts/local_perf.py using the same
supporting binaries on both sides. All absolute budgets passed. During
acceptance tests, validation took 39.49 ms against 33.75 ms, a 17% rise.
In two further runs without those services it took 35.89 and 40.09 ms,
both about 13% below the paired baseline. The 10,000-file report changed
by +0.4%, +27.8% and −15.6% over the three runs. Both engines had individual
samples over a second in the second run. This comparison does not support
a consistent direction for the report cost.

## Promotion boundary

The [assessment](../../.seikika/sql/assessments/sql-rollout/sql/engine.yaml)
passes for the measured staging pair. The 248-second window cannot
establish behavior across a scheduling cycle. Before enforcement, repeat
the checks with the target workload, child identities, quotas and page
counts. Verify the authorized subject list independently. Run the full
repository checks and obtain the operator's decision. Production remained
unchanged.

## Post-commit review

I checked the SQL assessment history from 189d6927 to 511900db. The latter
commit adds the release limits, implementation and measurements that
respond to the original capacity finding. With that history available,
I updated the temporary portal review and ran the report again. The two
remaining findings were `charter-adopted` and `rules-heard`. They require
actual adopter decisions and feedback.
