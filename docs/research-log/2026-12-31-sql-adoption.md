---
date: 2026-12-31
---

# SQL adoption after 0.22

## Which release did staging exercise?

I used the [Cloudflare procedure](../../examples/cloudflare-containers/sql-staging/README.md)
to replace the two staging Workers with the published 0.22.0 Linux CLI
and the public Acme fixture. The [record](../../benchmark/sql-022-stage.json)
binds the binary, immutable container image, Worker versions, first requests
and all ten warm windows. Both old bearer tokens returned 401 after rotation.
The first direct Node connection failed before HTTP. I enabled Node's
environment proxy for the staging host and kept it enabled for the trial.

The first authenticated check took 6,754 ms on the restricted reader and
5,071 ms on the full child. These were first requests on the new images.
The [test](../../examples/cloudflare-containers/sql-staging/test.mjs) checked
the CLI digest, SQLite migration, six-query metrics, empty field projections,
exact subjects and scorecard levels. Two callers each made 50 sequential
requests per window on the full child. The ten load tests spent 357.55 s
in aggregate, excluding setup and between-window checks. All 1,000 passed.
The slowest window median was 790 ms and the highest window p95 was 908 ms.
The longest request was 1,113 ms. Container peak was 343,298,048 bytes under
a 1 GiB limit. The declared staging bars were 45 s first response, 2 s median,
5 s p95 and 768 MiB peak. A worst window percentile does not estimate the
percentile for the pooled population.

The full child exposed five repositories and the reader exposed two.
Payments and Checkout each had two distinct portal and snapshot pairs.
Replay matched all seven rows offline. A denied second child stopped the
query without output. These are fixed bearer policies over public examples.
Production identity graphs, general provider paging and representative
customer load remain separate rollout gates.

## What changed for operators?

The [checks command](../../crates/seikika-cli/README.md#check-every-expected-subject)
plans the scope and every rule before acquisition. It shares one snapshot.
A missing item cannot silently pass a check because the rule filtered it
out. A bad scope can still omit an item. Operators need an independent
inventory and a known permission boundary. The six local readiness
decisions matched the native rules across three fixture states and the
live checkout. This is a shadow comparison. Existing job authority and
production enforcement are unchanged.

I ran the [four examples](../../examples/sql-standards/README.md) with
the source build, including the three real Linux clients below. I repeated
the captures with an empty environment and no executable search path.
Every replay matched its rows and exit code with zero HTTP reads. Synthetic
branch, deployment and SBOM cases are fit checks for the adapters. They
cannot establish a provider's permission coverage or production latency.

| Client | Release archive SHA-256 | Literal result |
| --- | --- | --- |
| DuckDB 1.4.3 | `c479794045d094058d3092e404e696508d6310b5d234a8c1945b745678f09d8d` | Integer in an array |
| StackQL 1.2.1139 | `d465ca78a99c79fa670269289c3c96dff972da067316c6d08adeb22bf9ee9a32` | Text in an array |
| Steampipe 2.6.0 | `786149cb4b43aca42e90c2a5f13072af36e0c4ac2d491274da58dcbaa943a50e` | Integer in a rows object |

The staging governance example made four reads with the new client and
reproduced four passes, two failures and one unknown from the saved
0.22 inputs. The provider trial exercised installed tools with fixed
literal queries. No external plugin or customer account was exercised.
The [operator study](../../experiments/sql-adoption/README.md) separates
reference controls from work by independent participants.

## Release verification

The [release review](../../.seikika/release-retrospectives/reviews/1073.json)
identified cold Windows installs as an open question. First-attempt
[CI](https://github.com/seikika/seikika/actions/runs/53028793758) and
[registry](https://github.com/seikika/seikika/actions/runs/53028793756)
jobs on 61d2582f took 1,382 s and 2,731 s respectively for the measured
stages. The combined 9,112 runner seconds exceeded the 8,087 s target.
Acceptance and registry also missed their individual 1,200 s and 900 s
targets. This comparison cannot attribute the difference to SQL.
The [native measurement procedure](../../experiments/sql-adoption/README.md#measure-a-native-cold-install)
retains linker timings and the candidate executable for integration.
I tested the linker's success and failure paths with the Linux C compiler.
Windows measurements remain outstanding.

## Checkout verification

The final embedded debug client SHA-256 was
`6afe0e3d8f7db5b9e221902dc971baf3d6215433533cbe897c11848d4e94ddc3`.
The unit and SQL integration suites passed 173 and 30 tests. Two separate
core-only tests verified helper refusal and forwarding. The SQL portal
passed 16 fixture checks. Its live readiness probe and shadow agreed.
The consumer suite passed 18 tests across 42 CLI and MCP inventory entries.
Both feature configurations passed Clippy with warnings denied.

The [authorization acceptance test](../../scripts/m3-acceptance.sh)
passed all 13 steps with two local replicas, PostgreSQL 17.12 and OpenFGA.
The first attempt inherited an error-only Rust logging filter and could
not observe the required startup message. I removed the filter and
restarted with a fresh cluster. A revoked token returned 401 on both
replicas. Membership removal took effect on both after 3.31 s against
the 60 s limit. All five database contract tests passed. Notification
delivery used the script's local test servers.

## Optimized binaries on 2027-01-01 UTC

Keep the embedded build as the default. The [packaging trial](../../benchmark/sql-packaging.json)
passed two of the three [registered criteria](../../experiments/sql-adoption/README.md#decide-what-to-install).
The core alone was 77,357,400 bytes and its median `--version` took 11.13 ms
against 11.05 ms for published 0.21. A full installation with the helper
used 241,085,560 bytes against 163,511,304 bytes for published 0.22.
The candidate alone was 163,728,160 bytes. Running a first standard
through the version-checking helper took 35.73 ms against 16.20 ms
embedded and 20.36 ms on published 0.22. These are 48 fresh Node-spawned
processes per cell with warm filesystem caches. The full CLI is the
helper in this experiment. A separately distributed engine with a smaller
protocol is unmeasured.

The candidate was built locally from the changes on top of a6208f7c.
It still reports the workspace version 0.22.0. The 023 file names mark
a local candidate build. Its SHA-256 was
`154f03e847815a8cd4ebda8da392b8c6547abb7a935d0747f40c28a9db55c179`.
I exercised the three real clients, core forwarding, all four example
standards, offline replay and the staging join with that binary. It ran
locally against the published server image. The optimized client agreed
with the earlier seven governance decisions, including the unknown.

### Paired release runs

I used the [CLI benchmark procedure](../../crates/seikika-cli/README.md#compare-the-sql-engines)
on Linux x86-64 with the earlier release-profile SQLite binary. Its
digest matches the [previous measurement](../../benchmark/sql-release.json).
I ran [published 0.22](../../benchmark/sql-022.json), then the
[local candidate](../../benchmark/sql-023.json), then reversed that
order for [candidate](../../benchmark/sql-023-repeat.json) and
[0.22](../../benchmark/sql-022-repeat.json). Each pair alternates engines
and retains eight process timings per engine after one warmup. Every
row matched. The selected Argo CD key produced exactly one loopback
request per query. All other queries used zero requests.

| Workload | SQLite ms | Candidate ms | SQLite MiB | Candidate MiB |
| --- | ---: | ---: | ---: | ---: |
| SELECT 1 | 8.20 / 11.08 | 9.42 / 14.14 | 25.1 / 25.1 | 51.1 / 51.3 |
| Catalog join | 32.31 / 57.28 | 33.61 / 72.23 | 46.0 / 46.4 | 79.9 / 80.1 |
| Workspace join | 29.57 / 31.16 | 20.41 / 21.52 | 34.0 / 34.3 | 71.8 / 71.9 |
| One Argo CD key | 8.92 / 22.76 | 10.62 / 40.61 | 25.7 / 25.6 | 56.5 / 57.5 |

Each cell shows both medians. Memory is sampled process peak RSS.
The candidate took 31% less time on the 20,000-path workspace join in
both runs. Startup and the keyed lookup lost both comparisons. The
catalog was within 10% once and slower on repeat. The lookup penalty
ranged from 19% to 78%. Use the direction with caution and avoid
extrapolating absolute costs from this host. SQLite used less memory
throughout. The release order and variance prevent a general speed
claim over 0.22.

Four reads on one snapshot cut time by 74% and 84% for the
[candidate](../../benchmark/sql-023-batch.json) and its
[repeat](../../benchmark/sql-023-repeat-batch.json).
[Published 0.22](../../benchmark/sql-022-batch.json) and its
[repeat](../../benchmark/sql-022-repeat-batch.json) saved 77% and 73%.
Use a batch or a complete checks file when rules can share evidence.

I ran the same batch with four workers and 100 fresh processes per
binary. All returned the four expected rows with no HTTP reads. The
[candidate](../../benchmark/sql-023-load.json) took 1.451 s, with median
and p95 SQL events of 42.05 and 69.73 ms. [Published 0.22](../../benchmark/sql-022-load.json)
took 2.127 s with 57.80 and 98.80 ms events. Event time excludes
startup. These short runs did not measure sustained capacity.
