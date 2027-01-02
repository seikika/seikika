---
date: 2027-01-02
---

# One default CLI for 0.23

Keep your existing installation. The default CLI handles the whole
[quickstart](../../npm/site/src/content/docs/start/quickstart.md), from
`init` and `install` through `doctor`, `validate` and `report`. It also
serves the portal. Existing scripts, manifests and lockfiles need no changes
to use these commands.

If a 0.22 job needs its original SQL planner, keep DataFusion enabled at
build time and select `--engine datafusion`. Replay a representative
capture before changing engines. Retain the previous executable and its
original inputs for rollback. A binary rollback cannot undo a database
migration.

## When an agent needs a smaller installation

Use the [remote client](../../crates/seikika-cli/README.md#optional-remote-client)
only on a machine that queries data or talks to an existing portal. It
supports the thirteen remote calls, SQL, federation, replay and the stdio
MCP bridge. It cannot evaluate a local portal. Use the default CLI for
local campaign reports, local previews and MCP trace export. Explicit
production, CI or OTLP endpoint settings fail on the client's bridge.

Every build writes one executable named `seikika`. Keep one per installation.
Use `seikika --version` to identify the client, `seikika --help` to list
commands and `seikika sql --engines` to inspect engine support. The short
`-V` form prints the plain version. No helper is downloaded to run an
unavailable command.

The earlier seven-build trial split package preparation from local checks.
That required two installations to follow the quickstart, and local setup
could suggest an unavailable command. The three dedicated package, local
and server builds were removed before release. Users testing those trial
archives should replace them with the default CLI. The SQL-only Cargo
configuration stays under test for existing source consumers.

## Release checks

Build the embedded UI from a clean checkout with the pinned toolchain,
Node 24 and the locked frontend dependencies. On Linux x86-64 GNU run

```sh
pnpm install --frozen-lockfile
pnpm build
bash scripts/check-embedded-assets.sh
export SEIKIKA_DISTRIBUTIONS_DIR="$PWD/target/cli-archives"
bash scripts/check-cli-size.sh build
(cd "$SEIKIKA_DISTRIBUTIONS_DIR" && sha256sum -c SHA256SUMS)
```

Choose a new output directory. The release job stages three test archives.
`standard` is the default CLI. `client` is the remote client. `complete`
is the default CLI with DataFusion enabled. The normal release publisher
ships the default CLI. The optional builds are available from source.
Checksums detect corruption. Obtain them and the archives from a trusted
build and test the selected binary in a private directory before replacing
an existing installation.

The [benchmark proposal](../../benchmark/proposals.json) covers command
contracts, startup, results and bytes per installation. The [grader](../../benchmark/cli-distributions.mts)
uses the existing Node harness conventions to time optimized Rust processes.
Replay its public controls with

```sh
node benchmark/cli-distributions.mts --controls | cmp - benchmark/cli-distributions.json
```

Build the references from the merged UI revision
`e086ee8590eedf6f6541de932b4c90b77fb310ac` with the same UI inputs
and dist profile. Use the published Linux GNU binary for 0.22.0. The
paired check verifies both reference digests. Place trusted candidate
binaries at `$bins/{lite,client,standard,complete}/seikika` with `lite`
built using `--no-default-features`. Set the two reference paths and run

```sh
export SEIKIKA_BASELINE_022="$v022" SEIKIKA_BASELINE_MAIN="$main"
export SEIKIKA_TRIALS_DIR="$(mktemp -d)"
bash scripts/check-cli-size.sh stage "$bins" "$SEIKIKA_TRIALS_DIR/release"
node benchmark/sql-packaging.mts "$v022" "$bins/lite/seikika" \
  "$bins/standard/seikika" "$bins/complete/seikika" >"$SEIKIKA_TRIALS_DIR/sql.json"
```

The 48 rounds rotate the starting process. Both timing references are full
CLIs. The size comparison uses each existing configuration's own baseline.
On GitHub these are the [UI build's measurements](https://github.com/seikika/seikika/actions/runs/53224097484/job/164821531750).
The paired comparison uses the local builds. The executable and unpacked
total must both fit. CI holds release notes constant across the comparison
so Version Packages can add its changelog entry. The paired test charges
the candidate for any new release notes. A separate cap covers each staged
tar.xz download. The Linux staging step applies xz's x86 filter before LZMA2.
The default publisher's archive rehearsal still uses cargo-dist settings.

Installed bytes count the executable, README, license and changelog. Add
connector binaries, caches and other operator-supplied tools separately.
The smoke test imports and validates a template, serves a fixture portal
with development authentication and checks a remote read and tool discovery.
It does not establish production capacity, network latency or user preference.

## Results on 2 January 2027

The [samples and digests](../../benchmark/cli-distributions-release.json)
use the default embedded UI, Node 24.22.3 and Rust 1.97.0 on Linux x86-64
GNU with a four-CPU quota. These pre-version binaries have the workspace
version 0.22.0. Repeat the checks after Version Packages updates the version.

| Build | Executable bytes | Unpacked bytes | Staged tar.xz bytes |
| --- | ---: | ---: | ---: |
| Default | 44,245,768 | 44,404,101 | 13,043,176 |
| Remote client | 7,608,552 | 7,766,885 | 2,581,088 |
| Default with DataFusion | 71,126,256 | 71,284,589 | 18,893,856 |
| SQL-only compatibility check | 7,453,928 | 7,612,261 | No archive |

The first build after sharing the remote parser exceeded main's 44,323,472
bytes by 2,040. Compiling the argument parser for size brought the final
default executable below main by 77,704 bytes. The DataFusion build saved
78,088 bytes against its own reference and the SQL-only build saved 72,704.
The accompanying files shrank by 462 bytes per installation.

The previous trial's DataFusion archive grew by 1,096 bytes against a
20,230,732-byte rehearsal. Applying the same x86 filter to the reference
gave 18,894,788 bytes. The candidate saved another 932 bytes. Most of the
download improvement therefore comes from compression. These figures
describe CI archives. Test the actual release publisher separately.

| Warm median, ms | 0.22 | Main | Default | Remote client | With DataFusion |
| --- | ---: | ---: | ---: | ---: | ---: |
| Version | 11.98 | 12.08 | 9.57 | 5.34 | 13.34 |
| Get help | 13.32 | 12.67 | 10.38 | 5.57 | 10.98 |
| Simple SQL | 14.25 | 12.99 | 10.96 | 6.72 | 11.10 |
| Catalog count | 45.68 | 52.36 | 42.25 | Unavailable locally | 46.51 |
| Validate | 32.92 | 35.80 | 31.49 | Unavailable | 34.66 |
| Fixture report | 47.60 | 51.77 | 45.18 | Unavailable | 47.27 |

All 42 paired comparisons passed. The default inventory retained 72 commands,
438 arguments and 28 MCP schemas. The offline HTML matched main byte for
byte. The SQL gate exercised 19 decision probes on each full engine
configuration. All 3,200 concurrent calls succeeded. The p95 values were
56.98 ms on 0.22, 58.72 ms on the default CLI and 54.06 ms and 58.46 ms
respectively with SQLite and DataFusion in the dual-engine build. No arm
crossed the sustained-loss threshold.

### Starter checks on real files

We ran `taskset -c 1,2 python3 scripts/local_perf.py --baseline BASE_DIR CANDIDATE_DIR`
five times per reference with the same helper binaries. Each run scored
nine documents in 10-file and 10,000-file Git repositories, checked grades
and recorded five timings after warmup. The default CLI's pooled report
medians were 249 and 304 ms against 266 and 289 ms on main.

Against 0.22, the initial 10-file comparison flagged a slowdown at 273 ms
versus 237 ms. Five more runs reversing the two directories gave 271 ms
versus 272 ms. The raw file records those runs under `reverse`, with the
new CLI as the baseline. Across all 50 samples per arm, the 10-file median
was 271 ms versus 251 ms, an 8 percent loss. The 10,000-file medians both
rounded to 320 ms. The smaller report remains worth watching on versioned
builds. The starter check is advisory. These results do not establish
a speedup on every workload.
