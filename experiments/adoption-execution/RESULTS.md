# Gold implementations detected 20 to 28 of the same 28 faults

**A larger inventory improved detection. Changing the review to passing
added no detections when the inventory stayed fixed.** On these four
repositories, a synthetic Gold approval could coexist with an inventory
of one file. That configuration missed eight faults. The Gold configuration
that refreshed its full list from Git detected every planted fault.

The [registered primary comparison](README.md) **failed**. Gold with a
fixed, initially complete inventory gained 28.6 percentage points over
Bronze, clearing the 20-point gain target. Its 85.7% recall fell short of
90%. It alerted on 40% of clean edits against a ceiling below 5%. All
eight alerts were legitimate changes to file membership. The refreshed
configuration cleared all three numerical bars in a secondary comparison.

## What changed the result?

Each row covers seven faults and five clean edits on each of four trees.
The clean columns split ordinary changes from moves and retirements.
Counts reflect new, targeted report findings. The CI exit code and the
adoption level answer different questions.

| Starting grade and file inventory | Faults detected | Recall | Ordinary alerts | Move or retirement alerts |
| --- | ---: | ---: | ---: | ---: |
| Bronze, none | 16/28 | 57.1% | 0/12 | 0/8 |
| Silver, none | 16/28 | 57.1% | 0/12 | 0/8 |
| Silver, fixed full | 24/28 | 85.7% | 0/12 | 8/8 |
| Gold, one file | 20/28 | 71.4% | 0/12 | 0/8 |
| Gold, fixed full | 24/28 | 85.7% | 0/12 | 8/8 |
| Gold, refreshed full | 28/28 | 100% | 0/12 | 0/8 |

All six configurations caught growth to 501 lines, an oversized nested
source, an unassigned language and removal of the negative fixture
assertion on all four trees. Three cases separated the configurations.

| Scope fault | No inventory | One file | Fixed full | Refreshed full |
| --- | ---: | ---: | ---: | ---: |
| Drop the first source from the connector | 0/4 | 4/4 | 4/4 | 4/4 |
| Drop the last source from the connector | 0/4 | 0/4 | 4/4 | 4/4 |
| Add maintained source inside an excluded directory | 0/4 | 0/4 | 0/4 | 4/4 |

The one-file inventory deliberately included the first target. Its result
cannot estimate the probability that a random omission will be detected.
For example, in ripgrep it protected `crates/cli/src/escape.rs` while
`crates/searcher/src/searcher/mmap.rs` could disappear from the
connector without an alert. The fixed full inventory caught both omissions.
It still missed `generated/maintained.rs`, a new tracked file outside
the connector selector that the independent Git list picked up on refresh.

Silver gained eight detections when we added a fixed inventory. Switching
the synthetic scope decision to pass produced the same 24 detections and
eight alerts. Gold with one file detected fewer faults than Silver with a
full list. A team cannot rank these implementations by grade alone.

## What would an operator see?

With refreshed enrollment the execution reminder reopened for 12 faults.
The unassigned language lowered the grade in four more cases. In the other
12 cases the grade stayed Gold even though the file-size rule or the
fixture check failed. Watch the underlying standards alongside adoption.
Only the 12 missing-subject cases returned exit 1 in this plain report
run. We did not run a baseline gate for these probes.

The fixed list correctly reported an absent expected ID after each
legitimate rename or retirement. These are false alarms under our
source-only definition of a clean edit. An operator who requires approval
for removals may want exactly those alerts.

## What did it cost to keep the list current?

| Frozen tree | Extension | Initial IDs | Bronze hits | Fixed Gold hits | Refreshed Gold hits |
| --- | --- | ---: | ---: | ---: | ---: |
| ky | ts | 99 | 4/7 | 6/7 | 7/7 |
| anyhow | rs | 37 | 4/7 | 6/7 | 7/7 |
| ripgrep | rs | 105 | 4/7 | 6/7 | 7/7 |
| node-rs | rs | 28 | 4/7 | 6/7 | 7/7 |

The refreshed arm generated a roster on each of 48 edits. Its contents
changed 20 times, with 16 additions and eight removals across independent
cases. The fixed arm left those 16 paths unlisted and eight obsolete IDs
enrolled. A rename changes two IDs. The summary's `writes` counter measures
content changes. These counts describe configuration churn. The study
did not measure review minutes or developer effort.

## Decision and scope

Prioritize a preview of membership changes alongside execution gaps.
Show new tracked paths missing from enrollment and flag removals for
review. Test that workflow against accidental deletion before crediting
automatic refresh in a new standard. A Git-derived list can silently
forget a deleted file. The benchmark treated deletion as legitimate and
cannot establish whether a removal was authorized.

This was a deterministic replay of 288 changes in disposable repositories
with real Seikika connectors and synthetic review decisions. We varied
one extension per tree, even in multilingual workspaces. All four trees
produced the same detection pattern. These repeated probes supply four
repository contexts, not 288 independent production incidents. The
[earlier study](../adoption-validity/RESULTS.md) used a different fault
mix, so its recall is not a before-and-after comparison. The
[independent audit](ADJUDICATION.md) checks the recorded outcomes.

## Reproduce the comparison

From the Seikika checkout with Python 3.11 or later, regrade the saved
[observations](observations.json) without running connectors. Use the
[proposal](proposals.json) to compare expected outcomes with the native
[calibration receipt](controls.json).

```sh
study=experiments/adoption-execution
python3 -B "$study/grade.py" | diff -u "$study/controls.json" -
python3 -B "$study/summary.py"
```

To collect fresh observations, use the frozen harness at
`0615f9ef8b88e4f7dade1c95466d5398f9b12cc3` in a separate checkout. The
implementation at `9478534f` is also the tree of the final PR commit
`146e9429` used to build the local binaries. Build the matching CLI,
connectors, seikika-facts and seikika-meta-signals. Put them on PATH
alongside Git and install PyYAML. The original run used Linux with
Seikika 0.19.0. Fetch only the four public archives over HTTPS with curl,
or supply an existing digest-matched directory. Use a temporary directory
outside the checkout. Keep assertions enabled.

```sh
study=experiments/adoption-execution
tmp=$(mktemp -d)
python3 -B experiments/adoption-validity/run.py "$tmp/sources" --fetch
RAYON_NUM_THREADS=1 python3 -B "$study/run.py" "$tmp/sources" "$tmp/run.json"
python3 -B "$study/summary.py" "$tmp/run.json"
```

The driver checks the [text digests](../gradual-discovery/trees.sha256)
before copying any inputs. Each tree runs in its own worker. Investigate
any assertion failure before comparing results. The runner saves the
complete panel only after every arm finishes.
