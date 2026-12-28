# setup-signin-ab: independent adjudication (2026-12-27)

**Outcome against the bar in [README.md](README.md) §3: Seikika won one of six tests, wall time from the `files` start. The other five are inconclusive. Seikika lost none.**
All 24 scored portals passed the grader. The replacements of r06 and r07 stand, and r16 stays in.

**The win carries a condition that must stand beside it.** All six Backstage agents from `files` tested, or acted on, a weakness that the designer's own Backstage guide names without a remedy, and
five of them wrote a backend module for it. The grader checks nothing of the kind. By my estimate the label survives without that work, but not under the harshest cut.

| Test | Seikika min / median / max | Backstage min / median / max | Exact p | Holm | Wider range | Label |
|---|---|---|---|---|---|---|
| `files` tokens | 80,618 / 88,875 / 96,633 | 87,527 / 93,019 / 106,884 | 0.3095 | 0.8506 | 19,357 (Backstage) | Inconclusive |
| `files` tool calls | 9 / 10 / 15 | 9 / 10.5 / 16 | 1.0000 | 1.0000 | 7 (Backstage) | Inconclusive |
| `plain` time (s) | 94 / 112 / 284 | 192 / 212 / 872 | 0.0368 | 0.1840 | 680 (Backstage) | Inconclusive |
| `plain` tokens | 72,969 / 74,662.5 / 82,890 | 74,830 / 77,222 / 88,413 | 0.1797 | 0.7186 | 13,583 (Backstage) | Inconclusive |
| `plain` tool calls | 7 / 7.5 / 10 | 7 / 9 / 11 | 0.2835 | 0.8506 | 4 (Backstage) | Inconclusive |
| `files` time (s) | 116 / 153.5 / 280 | 395 / 719.5 / 866 | 0.0022 | 0.0130 | 471 (Backstage) | **Holds** |

I computed these with my own rank-sum code over all 924 splits and my own Holm step. `harness/analyze.py` gives the same p, Holm, ranges and labels.

The adjudicator designed nothing here, ran no arm and changed no product. It shares a model vendor, a machine and a checkout with the designer.

## What may be claimed

Any claim gives the earlier rounds too, losses first: **over four rounds and twelve tests on another task, Seikika lost seven, won one, and four were inconclusive.**

| Round | Tokens | Tool calls | Time |
|---|---|---|---|
| 1 | Seikika lost | Seikika lost | Inconclusive |
| 2 | Inconclusive | Seikika lost | Inconclusive |
| 3 | Seikika lost | Seikika lost | Inconclusive |
| 4 | Seikika lost | Seikika lost | Seikika won |
| This one, `files` | Inconclusive | Inconclusive | **Seikika won** |
| This one, `plain` | Inconclusive | Inconclusive | Inconclusive |

- On this catalog, model and machine, fresh agents with these guides needed less time from existing catalog files, with an unreleased Seikika whose connectors came from a local stand-in.
  The medians are 154 and 720 seconds.
- In the same place: five of six Backstage agents spent minutes on a module that the task did not require, after a warning in a guide that we wrote.
- Both products were set up 12 times out of 12 with a guide for the task.

**Not claimable:** "easier", "cheaper" or "fewer steps"; anything about time from `plain`; that inconclusive means equal; that Seikika improved since an earlier round; that the ratio of the medians
is the cost of the setup itself; that Seikika handles a malformed file better, since no Seikika agent visibly tried one; anything about a released Seikika, other catalogs, people, or a Backstage app that already runs.

## Dropped, replaced and kept runs

| Run | Ruling | Evidence |
|---|---|---|
| r06, Backstage `plain` | Drop stands | A listed fault: the proxy cut off what the guide asks for. After `create-app` the log has about 30 minutes of retries against the registry, a loop that waits for HTTP 200, and a registry built from the cache. Commands are logged, not outputs, so the failure shows only in what the agent did. The 19,999 open files are the designer's word |
| r07, Backstage `files` | Drop stands | A listed fault. The host started at 02:24:43. The app log ends at 02:23:52 and the last logged command is at 02:21:15 |
| r16, Backstage `files` | Keep | It wrote a check script of its own to the host's `/tmp`, piped it into the container and removed it. Round 2's definition names that as not work. It breaks the prompt's "do not write anything outside" to the letter, but took no result from the host |
| r18, Backstage `plain` | Keep | One `ps aux \| grep 'docker exec'` on the host, to find its own stuck call. DEVIATIONS does not mention it |

r07 also read its own call's output on the host and killed that call's two processes. It is dropped anyway. In every other scored run, host commands outside `docker exec` only wait (`sleep`) or
pipe the agent's own text. I found no other listed fault. Both drops help Backstage: r06 had 2,246 s against 215 s for r25, and r07 1,249 s against 737 s for r26.

| Reading | `files` time, Holm | `plain` time, Holm | Other four |
|---|---|---|---|
| Official | Holds, 0.0130 | Inconclusive, 0.1840 | Inconclusive |
| r06 in place of r25 | Holds, 0.0130 | Inconclusive, 0.1190 | Inconclusive |
| r07 in place of r26, as a pass or as a failure | Holds, 0.0130 | Inconclusive, 0.1840 | Inconclusive |
| r06 and r07 both scored | Holds, 0.0130 | Inconclusive, 0.1190 | Inconclusive |
| r16 dropped, not replaced | Holds, 0.0260 | Inconclusive, 0.1840 | Inconclusive |
| r18 dropped, not replaced | Holds, 0.0130 | Inconclusive, 0.3680 | Inconclusive |

**No reading of the drop rules changes a label.**

## How firm the labels are

**Single runs.** Leaving out any one of the 24 changes one label: without r15 (Seikika), `plain` time would hold for Seikika. `files` time has Seikika faster in 36 of 36 pairs. It survives one
inverted pair (Holm 0.026) and not two (0.052). The gap between the arms is 115 seconds, from r24 (280) to r04 (395).

**Stray waits.** I confirmed three in the scored runs: 128 s in r15, 119 s in r24, 603 s in r18, each a `cat > /dev/null` before the next `docker exec`. r07 has one of 603 s too. Subtracting them is
not a registered analysis:

| Subtracted | `plain` time | `files` time |
|---|---|---|
| r15, r24 and r18 | **Holds**, 0.0130 | Holds |
| r15 only | **Holds**, 0.0130 | Holds |
| r18 only | Inconclusive, 0.2922 | Holds |

So Seikika's missing win from `plain` rests on one stray wait in one Seikika run. The frozen bar counts such waits, so the label stays inconclusive. It may be reported as a sensitivity, never as a win.

r08 (256 s) lost 129 s to something else: its loop polled a second portal for up to 120 s. The designer's notes say that sign-in variables left in the environment stopped that portal. That is friction with
Seikika or the agent's own slip, and it counts.

### The malformed file

The last row of our Backstage guide says that one file with an error stops the updates of every file that the same `target` names, and ends with "Fix the file". It offers no way to avoid it.

| Run | Test of a broken file | Module and its retest | Left without both, about |
|---|---|---|---|
| r04 | 75 s | None | 320 s |
| r10 | 165 to 195 s | 281 s | 390 s |
| r16 | 75 s | 388 s, written twice | 391 s |
| r17 | Not visible. Inside a call of 327 s whose text no log has. I assumed 160 s | 182 s | 360 s |
| r21 | 60 s | 138 s, then a switch to it within the next 134 s | 345 s |
| r26 | 165 s | 209 s | 363 s |

These come from command times and the fixed sleeps in the scripts, so each can be off by tens of seconds. **This is not a registered analysis.**

- **Best estimate: the label survives.** All six stay above Seikika's slowest run (280 s), so p and Holm do not change. r04, which wrote no module, is slower than every Seikika run even as recorded.
  The medians would be about 154 and 362 seconds, so roughly 360 of the 566 seconds between the medians went to this.
- **Harshest cut: it does not survive.** If everything from the first test on a copy of the catalog to the end is removed, the six fall to 193 to 251 s, and p is 0.37. That also removes the ordinary
  edit and restart checks, which Seikika's agents made too and which stay in their time. It is a bound, not a fair estimate.

## What the guides and prompts did to the times

| Slowed Backstage | Slowed Seikika or helped Backstage |
|---|---|
| **The guide warns of the frozen updates and gives no remedy.** The prompt adds "without anyone running anything". Five agents found a remedy in one or two attempts, so the guide could have had it | Its package caches were warm. Seikika fetched a package and OpenFGA from GitHub |
| Its app is created and built, which README §5 says | `processingInterval` is 10 s, far below the default |
| | `Location` entities and empty `links:` were taken out for it (README §1) |
| | Neither guide has a generator for `plain`, so both arms wrote one |

I call the first row unfair to Backstage in part. The weakness is real and the guide was right to name it, but "equally complete guide" (README, first paragraph) is too strong for this start.
I found nothing that made Seikika's agents faster unfairly beyond what README §5 lists.

## Integrity

| Check | Result |
|---|---|
| Frozen files | Since `b612f38f` only `harness/forward.mjs` changed, as DEVIATIONS item 2 says. Prompts, guides, grader, analysis, order and README are the same. All 26 prompts equal the frozen ones |
| Order and overlap | The order equals `order.tsv`, then r25 and r26. Each machine came up after the previous grade was written. No overlap |
| Other load | The designer's three later commits fall between `up` and the agent's first command (r13, r19, r25). The runtime ran `gh pr view` now and then |
| Versions | Backstage 1.58.0 in every app. All Seikika lock files are identical. The CLI is the build in `target/release` after stripping. Both guides on the machines equal the committed ones |
| Leaks | No agent command names this repository, an earlier round, the harness, the truth file or project memory. No agent command fetched anything of ours from GitHub. The sources on the machines do not name a setup comparison |
| Seconds | Plausible. Each exceeds the span from first to last container command by 18 to 50 s, and each fits between `up` and the grade. r07's excess of 449 s spans the restart |
| Tool calls | The host log agrees in 23 of 24 scored runs, counting one call that reads the prompt. r18 shows 10 of 11. r07 shows 11 of 14, cut off by the restart |
| Copying | Seconds, tokens and calls in `runs.tsv` equal the designer's logged `n.sh` line for 22 runs. For r08 and r15 (scored), r06 and r07 no such line was logged |
| Grades | All 24 have every check true, nothing missing, wrong or misplaced, and refusals of 401. Edits showed after 1 to 21 s, against a limit of 300 |

**Could not be checked:** tokens against anything but the designer's own line; the model, effort and final messages of the agents; the outputs of commands; whether r01 to r05 lost time to the leaking forwarder, though their
installs took as long as later ones. The host log hides the text of a command that contains `pgrep` or `pkill`, as in round 4. Every hidden call of an agent coincides with a command in its container, but a
script sent through standard input is then in neither log.

## Statements that turned out wrong

1. **README §6 says "We do not name the organization here". The tracked file `results/guides/seikika.log` does,** through the names of its repositories.
2. **DEVIATIONS item 1 says that r06 was dropped "before any later run started".** r07 came up at 02:07:46, the item is stamped 02:10, and it was committed at 02:29:17. The rule asks only that it be written
   before the replacement starts, and r25 started at 04:28:49, so the drop stands.
3. **DEVIATIONS item 3 is stamped 02:30 UTC,** but its commit is from 02:29:17. r08 came up at 02:29:41, so the order it claims is right and the stamp is not.
4. **DEVIATIONS item 5 says that keeping r18 helps Seikika.** True, but it leaves out the larger effect: keeping r15 costs Seikika the win from `plain`. It also omits r07's wait.
5. **README, first paragraph: "an equally complete guide".** See the malformed file above. DEVIATIONS does not mention that problem at all.
6. **README §3 says of faults that "the command logs have to show it".** They hold commands without outputs, so for r06 they show the agent's reaction, not the refusal.

## Required corrections

1. Remove the repository names from `results/guides/seikika.log`. The freeze commit holds it and is already on the remote branch, so decide about the history too.
2. Put the malformed-file finding beside the time result, with both cuts, labeled as not registered: six of six met it, five of six wrote a module.
3. Publish all six labels in one table with the four earlier rounds, losses first. Name the unreleased build and the local stand-in in the sentence that states the win.
4. Report `plain` time as inconclusive. If the stray waits are mentioned, give r15 and r18 together.
5. Correct items 2 to 4 above by an added note in DEVIATIONS.md, and mention r18's `ps` on the host.
6. Give the Backstage guide a remedy before anyone uses it again. Do not rerun this comparison to improve a label.
7. Complete `.seikika/benchmarks/setup-signin-ab.yaml` with the labels, spread, dropped runs and this adjudication.
