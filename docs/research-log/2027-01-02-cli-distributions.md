---
date: 2027-01-02
---

# Choosing a Seikika installation for 0.23

Keep **Standard** on a machine that prepares packages, scores a repository and
serves the result. Keep **Complete** when a job requires DataFusion. Choosing
one executable avoids a second copy of the runtime and keeps scripts that
invoke `seikika` working. The default Cargo features, binary name and package
manager installation paths remain the same.

## Choose the job first

| Job | Build | Check before switching |
| --- | --- | --- |
| Query files, providers, child portals or saved evidence | Lite | Run `seikika sql --engines` and replay a capture. |
| Work against a portal from an agent or laptop | Client | Set `SEIKIKA_URL` and a scoped `SEIKIKA_TOKEN`. Try `seikika get ID -o json`. |
| Prepare inputs in the build stage of an image | Packages | Run `seikika install --frozen PATH` against reviewed pins. Check the exit status and warnings. |
| Validate, test or score a prepared checkout | Local | Run `seikika validate PATH` and `seikika report PATH --fixtures -o json`. |
| Host a prepared portal and administer its store | Server | Check `seikika serve --help` and the service's existing readiness probe. |

Client includes Lite, the thirteen remote tool calls and the stdio MCP
bridge. Local includes Client, local portal SQL, previews and self-contained
reports. Neither includes the MCP trace exporter. Explicit production, CI
or OTLP endpoint settings on the bridge require Standard or Complete.
Use the full build when a workflow requests that exporter. The server keeps
telemetry, the hosted UI, push, token, migration and database verification.
Local can check a contract or generate its guard without connecting.

Roles use the same flags, manifest and lock formats as the corresponding
commands in Standard. Run `seikika --help` on the selected binary.
`describe` lists installed commands and, on a host, the server's tools.
Lite only has `sql`. Client's `campaign` always targets a remote portal.
A missing command fails in argument parsing. There is no helper lookup on
PATH, implicit installation or forwarding of credentials to another CLI.

Separate build and run stages must explicitly transfer their inputs.
Review and copy the lock, package cache or vendored tree and required
connector executables for the target platform. Do not copy Docker credentials
or an entire home directory. Provision OpenFGA separately when required.
If an image must run both `install` and `report`, use Standard, or compile
one binary with `--no-default-features --features local,packages`.
Check real connector availability with `doctor` in Local or Standard.
The release measurements cover CLI files. Connector binaries, input caches,
state and operator-selected tools remain additional costs.

## Build and replace safely

Use a clean checkout, the pinned Rust toolchain and Node 24. Build the
embedded UI once with the lockfile. Keep the default embedded diagram library
for an offline install. From the repository root on Linux x86-64 GNU, run

```sh
pnpm install --frozen-lockfile
pnpm build
bash scripts/check-embedded-assets.sh
export SEIKIKA_DISTRIBUTIONS_DIR="$PWD/target/cli-archives"
bash scripts/check-cli-size.sh build
(cd "$SEIKIKA_DISTRIBUTIONS_DIR" && sha256sum -c SHA256SUMS)
```

Choose an unused output directory. Each tarball contains one executable,
README, license and changelog. For a single build see the
[feature table](../../crates/seikika-cli/README.md). The build stages verified
Linux archives as CI artifacts. The normal release workflow still publishes
the default CLI. Do not infer a tagged release from a successful CI run.
Checksums detect corruption. Obtain them and the archives from a trusted
build before extraction.

Test the selected archive in a private directory with the production
configuration and fixture data before updating a job. Stop writers before
replacing an executable, keep the prior version for rollback and use an
atomic rename on the same filesystem. A binary rollback cannot reverse a
database migration. Check the contract and follow the store's rollback plan
separately. For a 0.22 SQL job, retain its original captures, choose Complete
and specify `--engine datafusion` until replay on SQLite matches the job's
required semantics.

## Release evidence

The [proposal](../../benchmark/proposals.json) defines the thresholds.
The [grader](../../benchmark/cli-distributions.mts) uses the existing Node
release harness conventions so it can inspect optimized Rust processes and
time their startup independently. No new Rust crate or runtime dependency
is required. Run the public controls with

```sh
node benchmark/cli-distributions.mts --controls | cmp - benchmark/cli-distributions.json
```

To repeat the measurements, place each trusted executable at
`$bins/ROLE/seikika`, using the lowercase role names. Build the references
from the UI merge `e086ee8590eedf6f6541de932b4c90b77fb310ac`, with the
same locked UI inputs and distribution profile. Use the published 0.22.0
Linux GNU executable. Set the paths to the two reference executables, then
run these commands from the candidate checkout with an idle host.

```sh
export SEIKIKA_BASELINE_022="$v022" SEIKIKA_BASELINE_MAIN="$main"
export SEIKIKA_TRIALS_DIR="$(mktemp -d)"
bash scripts/check-cli-size.sh stage "$bins" "$SEIKIKA_TRIALS_DIR/release"
node benchmark/sql-packaging.mts "$v022" "$bins/lite/seikika" \
  "$bins/standard/seikika" "$bins/complete/seikika" >"$SEIKIKA_TRIALS_DIR/sql.json"
```

The grader checks pinned executable digests before launching either reference.
A different compiler, frontend build or target may produce another digest.
Review those inputs before establishing a new reference. The 48 rounds rotate
the first executable and retain the unrounded process timings. The SQL gate
also uses concurrent fixture batches, negative cases and both engines. The
loopback bridge and template handoff check correctness outside the timed
workloads. These tests do not measure production traffic, remote API latency,
cold disk startup or operator preference.

The comparison counts the executable, README, license and changelog as
unpacked bytes in each arm. For ongoing CI verification the same release's
changelog contributes to both sides so generating release notes can proceed.
The paired benchmark uses the original changelog length for the reference.
Neither mode lets a smaller README compensate for a larger executable.

GitHub Actions built the same source tree in the
[UI release check](https://github.com/seikika/seikika/actions/runs/53224097484/job/164821531750).
The hosted executables measured 7,565,040 bytes for Lite, 44,379,672 for
Standard and 71,255,168 for Complete. Hosted verification uses those exact
limits. Local verification and the paired comparison use the local builds
below. Run both sides in the same environment when refreshing a reference.
The recorded timings use grader `36fb219a42e2`. Revision `74dfb8e3c76b`
added hosted limits and boundary controls. The paired test is unchanged.

## Results on 2 January 2027

The [raw samples and digests](../../benchmark/cli-distributions-release.json)
come from Linux x86-64 GNU with a four-CPU quota, Rust 1.97.0, Node 24.22.3
and the default embedded UI. We built the reference from the tree merged in
UI PR #1094 and checked the embedded source fingerprints in both checkouts.
These are pre-version builds. Both say 0.22.0 until Version Packages applies
the changeset. Verify the generated 0.23 build again before publishing.

| Selected install | Executable bytes | All unpacked bytes | tar.xz bytes |
| --- | ---: | ---: | ---: |
| Lite | 7,526,632 | 7,685,410 | 2,707,124 |
| Client | 7,805,568 | 7,964,346 | 2,799,260 |
| Packages | 16,019,240 | 16,178,018 | 4,376,836 |
| Local | 28,868,232 | 29,027,010 | 8,251,020 |
| Server | 32,742,728 | 32,901,506 | 10,277,692 |
| Standard | 44,323,472 | 44,482,250 | 13,938,548 |
| Complete | 71,204,344 | 71,363,122 | 20,231,828 |

The three existing executables matched their individual sizes on main.
Their accompanying files shrank by 17 bytes. The published 0.22.0
executable was 163,511,304 bytes. Installing Local and Packages together
would cost 45,205,028 unpacked bytes, so choose Standard on a shared host.
Cargo still compiles SQLx and telemetry through shared API dependencies for
Local and Packages. They do not expose the server's database administration
commands. Client builds without those crates.

| Median warm invocation, ms | Published 0.22 | Main | Standard | Local |
| --- | ---: | ---: | ---: | ---: |
| Version | 15.02 | 11.69 | 10.73 | 9.68 |
| Simple SQL | 13.35 | 10.84 | 9.61 | 8.98 |
| Catalog count | 37.71 | 40.29 | 38.76 | 39.65 |
| Validate | 45.31 | 43.16 | 38.52 | 38.43 |
| Fixture report | 44.76 | 49.40 | 43.50 | 43.12 |

The catalog count took 1.05 ms longer on Standard than on 0.22. Complete's
fixture report took 49.10 ms. These differences stayed inside the registered
limits. Standard preserved the 72 command records, 438 arguments and 28 MCP
schemas. The Local offline report matched the reference byte for byte.

The separate SQL comparison ran 19 decision probes on Standard, Complete
with SQLite and Complete with DataFusion. All four arms completed 800
concurrent batch calls apiece. The CLI's p95 query times were 82.22 ms on
0.22, 75.35 ms on Standard, 72.84 ms on Complete with SQLite and 82.28 ms
on Complete with DataFusion. The DataFusion arm lost four of eight paired
windows. No arm triggered the sustained load gate.

### Starter checks on tracked files

We also ran `python3 scripts/local_perf.py --baseline BASE_DIR CANDIDATE_DIR`
with the same helper executables in each directory to isolate the CLI change.
The raw file's `starterSamplesMs` records all attempts, including every
advisory over 10 percent. Standard has five runs against each reference,
each with five measured samples per workload. Local has one run against
each reference. Both report sizes returned the expected grades on real data.

The 10,000-file report varied most. Standard's pooled median was 318 ms
against 326 ms on main and 398 ms against 355 ms on 0.22. The latter
crossed the advisory threshold. Across those five runs the median paired
change was a 2.3 percent improvement. Repeating the 0.22 comparison five
times with `taskset -c 1,2` gave pooled medians of 323 ms on Standard and
313 ms on 0.22. One pinned run still flagged that report. These results
show variability and leave a small slowdown possible. Repeat the starter
check on the versioned bundles before changing the pinned local release.
