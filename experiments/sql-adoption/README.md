# SQL adoption protocol

Use the [SQL rollout design](../../docs/design/sql-readiness.md) for
deployment criteria and the [DX benchmark protocol](../../docs/design/dx-benchmarks.md)
for the independent operator comparison. Keep these decisions separate.

## Decide what to install

Use a Linux x86-64 host with Node 24, the pinned Rust toolchain and the
packaged UI. Use the published 0.22.0 GNU Linux CLI for `BIN22`. The
benchmark verifies its SHA-256 and fails on unexpected rows or status.
Run from the repository root. Stop unrelated compiles before timing.

```sh
work=$(mktemp -d)
build() {
  name=$1
  shift
  cargo build --locked --profile dist -p seikika-cli --bin seikika "$@"
  cp target/dist/seikika "$work/$name"
}
build lite --no-default-features
build standard
build complete --features datafusion-engine
bash scripts/check-cli-size.sh package "$work/standard" "$work/standard.tar.xz"
bash scripts/check-cli-size.sh check "$work/lite" "$work/standard" "$work/complete" "$work/standard.tar.xz"
node benchmark/sql-packaging.mts "$BIN22" "$work/lite" "$work/standard" "$work/complete"
```

The three builds are standalone alternatives. The four byte limits are
30,000,000 for lightweight, 52,000,000 for standard, 100,000,000 for
complete and 15,000,000 for the standard download. Treat a breach as a
release blocker. The earlier [delegation experiment](../../docs/research-log/2026-12-31-sql-adoption.md) used
a separate helper and different gates. That build has been retired.
`SEIKIKA_SQL_ENGINE` now accepts an engine name. Remove any old path.

Run one warmup and 48 fresh processes per variant, rotating first position.
Timing includes Node spawn and pipe overhead with warm OS caches. Compare
versions, tables, the first standard, exact replay of a 0.22 capture,
validation, fixture reports and four portal reads run separately or as a
batch. Each separate sample sums the four fresh process times. Keep raw
timings. Investigate changes over 10% on the same machine and repeat
before attributing a regression. A loss of more than 20% and more than
2 ms in at least 36 of 48 pairs fails the check. The harness exercises
the threshold with a consistent loss, transient noise and a small delay.

Before timing, the harness checks decisions on standard SQLite and on
both engines in complete. It checks missing grants, numeric comparisons,
invalid counts, downstream reads of failed checks and healthy controls.
Any unexpected exit status, result or engine stops the comparison.

Run eight rounds, rotating the first variant. Each window starts four
workers that each run 25 batches. Require the expected answers, four
queries and zero HTTP reads every time. Wall time includes process
overhead. Median and p95 use the CLI event duration. Keep every window,
including the first. A candidate fails if its p95 exceeds the published
0.22 p95 by both 10% and 2 ms in at least six of eight rounds. Check
the pooled p95 and per-round losses even when the gate passes.
Use the [paired benchmark](../../crates/seikika-cli/README.md#compare-the-sql-engines)
separately for peak RSS, joins and loopback reads. For the engine comparison, pass the same complete candidate twice.
The harness explicitly requests SQLite and DataFusion and verifies the
reported engine. Only the packaging command above compares the published
0.22.0 distribution to the current alternatives.

## Compare operator work

**Pending independent participants.** The earlier [single-query study](../sql-operator/RESULTS.md)
tied Git and Node. This follow-up tests editing and auditing two rules
when observations disappear. Give three fresh participants per arm the
same task, synthetic source interface and Node 24. Randomize order within
each pair. Isolate participants from each other, this checkout, answer
keys and grading data. Give both arms 20 minutes, local help and a blank
directory. The SQL arm gets the CLI, command reference and source
definitions. The alternative gets Node and the identical JSON inputs.
Keep the first submission, elapsed time, changes, commands and diagnostics.
Review untrusted submissions before running in an isolated environment.
Void a pair for contamination or harness failures and record the reason.

Give each participant [TASK.md](prompts/TASK.md) and only their assigned arm's
instructions. Freeze and save each submitted file before testing. After
review, substitute that file for its matching calibration control.
Use the three [pinned forks](../../.seikika/benchmarks/sql-adoption.yaml) in
order, one per pair. Supply both participants with the same file names
as inventory IDs and a small sample response. Export the index without
executing any fork code. The grader adds synthetic observations to the
full list and compares every decision with an independent answer key.

```sh
p=experiments/sql-adoption
git -C "$FORK" ls-tree -rz --name-only "$REVISION" > "$TREE"
node "$p/grade.mjs" "$TREE" "$p/control.yaml" target/debug/seikika
node "$p/grade.mjs" "$TREE" "$p/control.mjs"
```

Check captures manually for preserved inputs. Disqualify solutions that
hard-code the cases or contact a service. The grader uses a temporary
working directory per case and removes both inputs for replay. It provides
no process or network isolation. Keep the operator sandbox separate.

Each submission must return the correct set of subjects, rule names,
outcomes and exit code for healthy, failing, absent, NULL, duplicate and
empty inputs. Include a changed inventory and a partial source. Preserve
a capture and repeat without the source. Grade exact outcomes. A false
pass fails the arm. Require all three SQL submissions to pass all cases,
at least as many full successes as Node and at least 20% lower median
completion time to claim faster authoring. Count unfinished attempts at
20 minutes and zero correct. An independent judge must check all outputs
and protocol adherence. Publish ties and failures. Local regression tests
and client probes supply no participant evidence.

## Measure a native cold install

Use three clean pairs of Windows 2025 x64 runners with the same MSVC,
Rust, Node, CPU, memory and egress configuration. Alternate the order of
0.21.0 and 0.22.0 across pairs. In a Visual Studio x64 developer shell,
use a short new absolute work directory outside all worktrees.

```powershell
node benchmark/windows-install.mts 0.21.0 C:\trial21
# On the other fresh machine
node benchmark/windows-install.mts 0.22.0 C:\trial22
```

Preserve install.json, binary.json, Cargo's timing report in
`target/cargo-timings` and the staged executable for the corresponding
native consumer test. Never reuse target or registry directories across
runs. Report the wall time of every first install, the compiler critical
path from Cargo and the individual linker durations. Parallel links
overlap compilation. Subtracting their sum from wall time would give
a misleading compilation time. Keep failed attempts. The real linker
must be supplied by the MSVC environment. The probe does not qualify a
release. Run the [registry smoke workflow](../../.github/workflows/crates-registry-smoke.yml)
including integration and refusal tests before changing release jobs.
