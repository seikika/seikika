---
date: 2026-12-26
---

# The first maintainer retrospective: what cost sessions time, and what was fixed

This round looked at the Backstage effort, where five to eight sessions worked at once on 25 and 26
December. It read the recent transcripts of five sessions, asked the three that were working, and
measured GitHub Actions with `scripts/retro.py --days 1` at 13:53 UTC. It read each transcript's newest
100 events, not the whole of it.

## What GitHub ran in 24 hours

| Measure | Count |
|---|---|
| Workflow runs that ended | 866 |
| Failed, cancelled, started again by hand | 78, 242, 62 |
| Failed jobs | 218, taking 1,670 runner minutes |
| Failed jobs whose log shows an exhausted API quota | 149 (68%) |

The quota had one main cause. The fuzz workflow listed every stored artifact, 14,629 by now, up to four
times a run. #832 stopped that on main. The quota readings that jobs print rose by about 500 calls a run
before it, and by 27 during the first full pull request run after it (13:23 to 13:33 UTC).

## What sessions did without reporting it

| Pattern | Seen in | Cost | Now |
|---|---|---|---|
| Private scripts in `/tmp` that repeat ci.yml, each with other gaps | The three sessions that ran suites | 25 to 45 minutes a round, and a push for each gap | `scripts/ci-local.py start` reads ci.yml |
| `export PATH=… MISE_…=… SEIKIKA_OPENFGA_BIN=…` before most commands | All five | Small each time, and OpenFGA tests are skipped silently without it | `scripts/ci-local.py exec -- COMMAND` |
| Six release builds to measure small changes | Two sessions | 5 to 9 minutes each | `cargo build --profile quick` |
| A full disk, shown as "linking with cc failed" or a Python traceback | Two sessions | Wrong guesses at the cause | `ci-local.py` clears old output and checks the space first |
| A pinned `gofmt` that go.dev refuses to a cloud session, which made the whole tool setup fail | Every cloud session | Each worked from a partial setup | It comes from Go's module proxy. Its hash matches sum.golang.org |
| Vale's "0 errors in 0 files" taken for a pass | One session | A false pass | `check:writing` fails and says that nothing was checked |
| A coverage ratchet that lists a crate's old uncovered lines | One session | Four rounds of several minutes | `scripts/rust_coverage.py --new origin/main CRATE` |
| A missing `ui-dist` that does not say what makes it | One session, twice | Minutes | The failing source line names the command |
| `assess brief` running every connector, among them the runner that tests the CLI | One session | Stopped after five minutes, for one of four entities | It runs only what supplies the entities, and takes several. Four testing contracts took 38 seconds |
| `check-generated.sh --write` running the whole ratchet report twice | Two sessions | 300 to 400 seconds each time | One report checks and rewrites |

## What the local rounds showed

`ci-local.py start --all` ran on a 4-CPU cloud session, as root, against effort branch c8f4cc6f.

| Round | Result | What it taught |
|---|---|---|
| 1 | 154 steps passed, 31 failed | Nearly every failure was a difference from CI: Node 22 for 24, a shallow clone, PostgreSQL refused under `/root`, blocked hosts, and jobs with other Cargo profiles rebuilding a shared `target/` |
| 2 | Stopped at 41 minutes on a full disk | One cause became 25 failures. Line tables were most of a 42 GB `target/debug`. The round now builds without them and ends with one reason when the disk is nearly full |
| 3 | 170 steps passed, 5 failed, in 67 minutes with other builds beside it | Two were faults of the change under test: a task that broke the task standard, and the baseline that followed from it. One was on the effort branch, where GitHub's run had failed the same way. The scale gate read 0.8% above CI's count for the same base and crossed its 2% limit. The report-state probe hit its 5-minute limit under the load of those other builds |

M2, M3 and M4 acceptance passed as root in round 3. Three things stay unshown there: the confinement
test, which needs an ordinary user, the steps that need Docker, and the read of a stored artifact.

## Left for a later round

- #906: the release pull request's Pages job fails on docs that name an old version.
- #907: Rust coverage takes 246 seconds of the ratchet report.
- #908: a new module, tool or connector needs edits in lists that only CI names.
