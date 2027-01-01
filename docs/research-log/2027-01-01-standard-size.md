---
date: 2027-01-01
---

# What still fits in the standard executable?

The standard CLI went from **54,346,128 to 45,933,968 bytes** on GNU Linux
x86-64, a 15.5% reduction. The local tar.xz rehearsal went from 14,908,148
to 14,006,584 bytes. We kept the same runtime, both encodings of the
portal, the standalone report and panic unwinding.

Only the [distribution profile](../../Cargo.toml) changed. Full link-time
optimization lets LLVM optimize across crate boundaries. For
`seikika-model`, `opt-level = "s"` limits code growth while retaining
more optimizations than the workspace's size-first `"z"` setting. The
development, quick and ordinary release profiles stay as they were.

| Build | Executable bytes | Rehearsal bytes |
| --- | ---: | ---: |
| Original ThinLTO, model at 3 | 54,346,128 | 14,908,148 |
| Full LTO, model at 3 | 48,286,992 | 14,561,100 |
| Full LTO, model at s | 45,933,968 | 14,006,584 |

There is a build cost. A pilot relink of the original CLI with cached
dependencies took 5 min 8 s with ThinLTO and 11 min 41 s with full LTO.
The jobs overlapped on a four-CPU host and the ThinLTO command also
recorded linker inputs. Treat this as a warning about packaging time.
A clean full-LTO build at model level 3 took 23 min 24 s. The final
model experiment reused dependencies, so its build time cannot establish
a clean-build comparison.

## Where the bytes went

I profiled the standard build after the [SQL packaging work](2027-01-01-sql-size.md)
with Rust 1.97. The starting SHA-256 was
`968cd671240d71b2d1d26527f0d8d5fef2357f0bd42d286c34c0f1a1995ac859`.
Replaying the captured link with symbols stripped reproduced that exact hash.

| File contents | Original bytes | Final bytes | Saved |
| --- | ---: | ---: | ---: |
| Machine code | 28,668,716 | 24,869,164 | 3,799,552 |
| Read-only data | 11,034,904 | 10,798,232 | 236,672 |
| Unwind tables, frame index and exception handling | 7,526,296 | 5,219,348 | 2,306,948 |
| Dynamic and PLT relocations | 3,975,528 | 2,574,888 | 1,400,640 |
| Read-only data requiring relocation | 2,706,344 | 2,375,784 | 330,560 |
| Global offset tables | 342,056 | 4,608 | 337,448 |
| Remaining sections, headers and padding | 92,284 | 91,944 | 340 |

The linker map assigns 16.51 MB of code to Seikika objects. The largest
objects are the CLI (4.00 MB), API (3.96 MB), model (3.22 MB), JSON
Schema (1.52 MB), SQL parser (1.38 MB), SQLite (1.18 MB), connector core
(1.06 MB) and derivation (1.05 MB). These are linked contributions after
inlining and generic specialization. Removing a dependency would also
change its callers, so the numbers cannot predict those savings.

I searched the executable for the complete byte sequences produced by
the UI builds. All seven portal files were present twice, occupying
4,491,945 bytes plain and 1,465,342 bytes gzipped. The separate offline
report template and script use 1,614,536 bytes. Keeping the report
ready for direct output avoids decoding it on every fresh CLI export.

## What went wrong in smaller experiments?

| Experiment | Bytes | Why it stayed out |
| --- | ---: | --- |
| ThinLTO and gzip-only storage for portal assets | 49,873,936 | First identity read requires decoding |
| Same change with model at s | 47,486,864 | Same first-read cost |
| Full LTO with model at 3 and gzip-only storage | 43,768,336 | Slower first read and persistent private cache |
| Final profile with packed relocations | 43,404,248 | Raises the Linux loader requirement |
| Full LTO at 3, gzip-only storage and packed relocations | 41,168,600 | Both limitations |

The [portal](../../crates/seikika-api/src/ui.rs) can return a static slice
immediately for either encoding. I tried keeping just the gzip slices and
caching each decoded file on demand. Six fresh servers per build served
all seven assets over loopback. Each representation had one initial and
ten repeat reads per server. The harness compared bodies, content lengths,
encoding, cache and Vary headers, and checked refusal of both encodings.

Median first identity delivery of the 2.66 MB diagram library took
22.68 ms in the full-LTO gzip-only experiment, 3.21 ms with the matching
full-LTO control and 2.24 ms in the final build. Warm times of 3.14,
2.95 and 3.04 ms hid the penalty. Median server RSS after both
representations was 73,594, 66,462 and 65,238 KiB respectively.
The cache would also turn file-backed pages into private heap allocations.
The experiment and its direct compression dependency were removed.

Safe identical-code folding reproduced the starting hash. Unrestricted
folding saved 1,260,672 bytes but can merge functions with distinct
observable addresses. The original has 165,317 relative relocations.
Adding `-z pack-relative-relocs` alone saved 3,919,800 bytes on that
build. It introduced `GLIBC_ABI_DT_RELR`, which requires glibc 2.36.
Published 0.22 references glibc through 2.35. The local toolchain already
references 2.39, so local execution alone cannot certify compatibility
with the release environment. We also kept unwinding because a task
panic should not abort the entire server.

## How did the CLI perform?

The direct comparison used the [packaging workloads](../../benchmark/sql-packaging.mts)
on the same host with warm OS caches. A local copy substituted the
original standard binary for the historical reference and rotated all
three standard builds. It ran one warmup and 48 fresh processes per arm
for each command, including spawn and pipe time. The separate workload
sums four launches. Values are medians in milliseconds.

| Workload | Original | Full LTO | Full LTO and model at s |
| --- | ---: | ---: | ---: |
| Version | 16.36 | 13.05 | 13.15 |
| Tables | 15.05 | 12.73 | 12.31 |
| First SQL check | 14.84 | 13.11 | 12.48 |
| Replay | 13.63 | 10.95 | 10.70 |
| Validate reference portal | 42.37 | 37.79 | 37.47 |
| JSON fixture report | 57.82 | 48.74 | 48.64 |
| Four separate reads | 202.07 | 171.90 | 178.61 |
| Batched reads | 55.40 | 49.49 | 48.60 |

A separate 24-round rotation discarded stdout. Validating Seikika's
own `.seikika` took 191.94, 179.84 and 191.56 ms respectively.
Standalone HTML export took 77.91, 73.22 and 70.71 ms. Both candidates
reproduced the original HTML and the complete `describe` stream byte for
byte (72 commands, 442 arguments and 28 tools). Each passed 40 SQL
integration tests, 18 consumer tests and 14 negative controls.

I adapted the [paired Rust harness](../../crates/seikika-cli/examples/sql_benchmark.rs)
to select SQLite on both arms. It checks rows and request counts and
samples peak RSS from Linux procfs. The eight paired measurements per case
do not support a general claim about memory. Median peak KiB moved
from 23,282 to 23,610 for startup, 46,798 to 43,348 for the catalog,
29,348 to 29,708 for a workspace join and 26,348 to 27,898 for a keyed read.

## Investigate the concurrent result

The first four-worker run was close to the [failure threshold](../../experiments/sql-adoption/README.md).
The gate counts windows where the candidate's p95 exceeds the original by
both 10% and 2 ms. Six losses in eight windows fail. Each window contains
100 validated four-query batches. The CLI's elapsed metric excludes launch
and exit. I repeated the load portion three more times with just the
original and final builds, alternating first position.

| Block | Original p95 ms | Final p95 ms | Windows over threshold |
| --- | ---: | ---: | ---: |
| First, with both candidates | 59.35 | 63.51 | 5 of 8 |
| Repeat 1 | 66.58 | 64.59 | 2 of 8 |
| Repeat 2 | 86.23 | 85.46 | 3 of 8 |
| Repeat 3 | 65.30 | 62.32 | 3 of 8 |

Pooled across 3,200 calls per build, median elapsed time moved from
38.83 to 37.95 ms, p95 from 70.37 to 72.49 ms, and total wall time
from 48.64 to 48.16 seconds. The repeats did not reproduce a consistent
tail regression. They also do not establish equal tail latency under a
different production workload.

## Check the release boundary

The [raw measurements](../../benchmark/sql-standard-profile.json) keep
the direct trials, repeats, paired reads, HTTP samples and a separate
run of the unmodified release benchmark against published 0.22. That run
checked all 72 commands, 438 previous arguments and 28 MCP tools.
Standard passed every workload. Its four-query batch median was 43.44 ms
against 50.52 ms and its concurrent p95 was 58.63 ms against 81.03 ms.
Machine load varied between runs, so compare arms within a run.

The lightweight build also used full LTO and measured 7,513,832 bytes.
Complete was the existing 87,355,640-byte ThinLTO control for both SQL
engines. That control does not qualify a newly linked Complete build.
These results cover local GNU Linux x86-64. The follow-up below uses
rebuilt candidates. Other release targets and the published archive
remain outside this comparison.

The [size check](../../scripts/check-cli-size.sh) now enforces
52,000,000 bytes for standard, including the member inside its archive.
The 15,000,000-byte download limit is unchanged. The previous archive
passed the download limit and failed the new member limit. The final
rehearsal passed both. Follow the [release procedure](../design/sql-readiness.md#enforce-the-linux-size-and-compatibility-budgets)
before promotion.

## Check the reviewed build

After the SQL review and mobile catalog fix, I rebuilt all three
executables and checked the embedded assets in Standard and Complete.
The [release results](../../benchmark/sql-023-release.json) record each
binary's digest, every timing sample and the archive size. Standard
measured 45,944,336 bytes, Lite 7,526,632 and Complete 72,826,104. The
Standard archive measured 14,016,900 bytes. The benchmark checked all
72 commands, 438 arguments and 28 MCP tools from 0.22. All 19 decision
controls passed on Standard and on both engines in Complete.

The [benchmark](../../benchmark/sql-packaging.mts) passed twice against
published 0.22. Each serial workload rotates the order over 48 rounds.
The pressure test measures the CLI batch timer under four callers in
eight windows of 100 calls per engine.

| Run | Four-query batch median, ms | Concurrent p95, ms | Standard loss windows |
| --- | ---: | ---: | ---: |
| First, 0.22 → Standard | 81.63 → 62.65 | 152.73 → 177.09 | 3 of 8 |
| Repeat, 0.22 → Standard | 73.50 → 64.06 | 142.63 → 153.97 | 2 of 8 |

The overall concurrent p95 rose in both runs. The gate requires a loss
above both 10% and 2 ms in at least six windows. Neither run met that
condition. Both runs finished the 800 Standard calls faster in total.
The first report median rose from 63.19 to 64.88 ms and fell on repeat.
Retain the tails when comparing results from the release runner.

Both [Cloudflare staging readers](../../benchmark/sql-023-stage-review.json)
ran the Standard executable from that comparison in the same image.
The two callers completed 100 checks twice with zero failures and a
peak of 204,161,024 bytes. Median latency rose from 216 ms on the
[earlier deployment](../../benchmark/sql-023-stage-thin.json) to 804 ms
on both runs. The p95 rose from 651 ms to 1,295 ms and 909 ms. The
repeat logged median batch time of 463 ms, acquisition of 407 ms and
execution of 0.78 ms. These are separate percentiles. The client used
the environment HTTP proxy, and deployments were measured at different
times. This comparison cannot isolate the cause of the increase.
Both runs stayed within the
[staging limits](../../examples/cloudflare-containers/sql-staging/README.md).
This test covers SQLite on the staging fixture only.

### Check integration with main

I built the combined tree of `6c815d37` and `cd474854` after main changed
package installation, the CLI help and the hosted UI.
Standard measured 45,991,056 bytes and its archive measured 14,027,792.
All 44 SQL tests and six readiness checks passed. The subsequent Cargo
change declares the portal requirement for the new package pin test.
I compared Cargo metadata across that change. Every non-test target,
feature and dependency matched.

The [integrated staging receipt](../../benchmark/sql-023-stage.json)
identifies both readers and the shared image. Immediately after credential
rotation, a request to the restricted reader with an extra SQL
parameter returned 401 instead of the expected 404. The cause is unknown.
Two complete reruns using the same tokens returned 404 for that request
and 401 for both retired grants. Each ran 100 warm checks with two
callers. Median latency varied from 275 to 807 ms and p95 from 905 to
1,011 ms. The highest observed peak was 204,861,440 bytes. Verify the
new grants and the refusal status before moving traffic after a rotation.

## Reproduce the profile

Build the [embedded UI](../../npm/ui/README.md) first. Use the same
checkout, toolchain and UI throughout. Keep each output before the next
build overwrites it. To isolate the intermediate build, keep just the
model override. The final build needs neither override.

```sh
work=$(mktemp -d)
cargo build --locked --profile dist -p seikika-cli --bin seikika \
  --config 'profile.dist.lto="thin"' \
  --config 'profile.dist.package.seikika-model.opt-level=3'
cp target/dist/seikika "$work/original"
cargo build --locked --profile dist -p seikika-cli --bin seikika
cp target/dist/seikika "$work/final"
size -A "$work/original" "$work/final"
bash scripts/check-cli-size.sh package "$work/final" "$work/final.tar.xz"
```

For a per-object map of the original on Linux with rust-lld, capture
the final link. The archive contains local paths and intermediate
objects. Keep it private.

```sh
cargo rustc --locked --profile dist -p seikika-cli --bin seikika \
  --config 'profile.dist.lto="thin"' \
  --config 'profile.dist.package.seikika-model.opt-level=3' -- \
  -Cstrip=none -Clink-arg=-Wl,--reproduce="$work/link.tar"
nm -S --size-sort -C target/dist/seikika | tail -25
tar xf "$work/link.tar" -C "$work"
lld="$(rustc --print sysroot)/lib/rustlib/x86_64-unknown-linux-gnu/bin/gcc-ld/ld.lld"
(cd "$work/link" && "$lld" @response.txt --strip-all --Map="$work/map" -o "$work/replay")
cmp "$work/original" "$work/replay"
```

Sum the hexadecimal sizes of input sections marked `:(.text` in the map
by object name. Exclude symbol rows to avoid counting the same bytes twice.
Use the file length for the total. Zero-filled sections such as `.bss`
reserve memory without taking that space in the file.
