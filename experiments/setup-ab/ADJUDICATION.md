# setup-ab: independent adjudication (2026-12-25)

**Outcome against the bar in [README.md](./README.md) §4: S1 (time) is inconclusive. S2 (tokens) and
S3 (tool calls) fail: Backstage's agents used fewer of both. No run is dropped.** All ten portals
passed the grader, so both products could be set up reliably under these conditions.

| Hypothesis | Seikika min / median / max | Backstage min / median / max | Exact p | Holm | Wider range | Label |
|---|---|---|---|---|---|---|
| **S1, time (s)**, primary | 454 / 490 / 664 | 375 / 543 / 722 | 1.0000 | 1.0000 | 347 (Backstage) | **Inconclusive** |
| **S2, tokens** | 157,292 / 159,708 / 169,138 | 83,137 / 95,336 / 115,512 | 0.0079 | 0.0238 | 32,375 (Backstage) | **Fails** |
| **S3, tool calls** | 25 / 27 / 31 | 8 / 12 / 14 | 0.0079 | 0.0238 | 6 (both) | **Fails** |

The adjudicator is an agent that did not design the experiment or run an arm. It shares a model
vendor and a checkout with the designer. I did not see the agents' final messages or the runtime's
usage reports. **The seconds, tokens and calls in `runs.tsv` were copied by the designer, and I could
not check them at the source.** What I could check is below.

## What may be claimed

- Fresh agents set up a working catalog API with either product, five times out of five.
- Seikika's agents used more tokens (median 1.7 times) and more tool calls (median 2.3 times). Every
  Seikika run used more of both than every Backstage run.
- No difference in wall time was shown.

## What may not be claimed

- **That Seikika is faster to set up.** Its median is 53 seconds lower, but its mean is 9 seconds
  higher, and it was faster in 12 of the 25 cross-arm pairs. Do not quote the medians as a lead.
- **That the two take equal time.** The design only finds large differences.
- Anything about people, production deployments, browser sign-in, interfaces, or teams without
  descriptor files. None was tested.

## Checks

| Check | Result |
|---|---|
| Freeze | `git diff b8260be` shows no change to the README, prompts, harness, `proposals.json` or `controls.json`. `render.py --check` passes. The first logged command is 15 seconds after the freeze commit |
| Statistics | Recomputed with separate code over all 252 splits. U is 13, 25 and 25 of 25. It matches `analysis.json` |
| Grades | All ten files show six true checks, no missing or wrong entity, and refusals of 401. Edits appeared after 6 to 102 seconds, against a limit of 300 |
| Versions | The grader does not check them. The run directories show Backstage 1.58.0 five times and Seikika 0.17.0 five times |
| Order | First commands: s1 06:23, b1 06:31, b2 06:42, s2 06:49, s3 06:58, b3 07:06, b4 07:19, s4 07:26, s5 07:36, b5 07:49 (UTC). This is S B B S S B B S S B. Each starts after the previous grade was written, so none overlap |
| Reported time | Each figure exceeds the span from first to last logged command, by 19 to 98 seconds. That is plausible, and it is only a lower bound |
| Leaks | No logged command names the harness, grader, truth file, project memory or a host path. The removed paths I checked are absent from Seikika's source tree. s1, s3, s4 and s5 tried to open `examples/acme-live`, which was not there |

The log holds only `docker exec` commands. Scripts piped to `bash -s` are not in it, and neither is
anything run on the host. **s2 reports 28 calls and its log has 27 commands**, so at least one call
sent nothing to the container, and the notes do not say what it was. A search of the scripts and
files left in the run directories found no trace of the harness or a host path, apart from the
grader's own late component, which three of the agents' readers had cached.

## Drop decision: none

The notes report a host `sleep` in s3 and b5, and `sleep`, `timeout` and one `cat` of the agent's own
tool output in s5. The rule drops a run whose log or report "shows work outside the container".
I read *work* as doing part of the task there or reading something the container did not supply:

- `sleep` and `timeout` wait for or wrap a container command. They produce nothing.
- s5's `cat` showed text that its own container command had already printed.

These break the prompt's stricter sentence ("do not read, write or run anything outside it"), and the
README does not define *work*, so another reader could decide otherwise. The effect on the labels:

| Runs dropped, not replaced | S1 | S2 and S3, Holm |
|---|---|---|
| None | Inconclusive | 0.0238, fail |
| Any one of s3, s5 or b5 | Inconclusive | 0.0476, fail |
| s3 and s5 | Inconclusive | 0.1071, inconclusive |
| s3 and b5, or s5 and b5 | Inconclusive | 0.0857, inconclusive |
| All three | Inconclusive | 0.1714, inconclusive |

- **S1 does not depend on this decision.** It stays inconclusive in every row, and also with
  replacement runs of any speed.
- **S2 and S3 do depend on it if two or more runs go.** The arms stay completely separated in every
  row, so the change comes from having fewer runs, not from different evidence. The registered
  remedy is replacement, and new runs like the ones seen would keep both labels.
- Keeping the runs is the reading that goes against Seikika on S2 and S3. Dropping them to turn two
  losses into "inconclusive" would not be justified by what the agents did.

## Limits that matter most

1. **Power.** Backstage's times span 347 seconds and Seikika's 210. Differences much smaller than
   that cannot be seen with five runs.
2. **Wall time includes chosen waiting.** Agents in both arms spent minutes on polling and sleeps to
   test updates. S1 measures how thoroughly an agent checks as well as how hard the product is.
3. **Every agent had Seikika's `AGENTS.md` in context.** That should favor Seikika, so it is unlikely
   to explain the losses on S2 and S3. It is one more reason not to read S1 as a lead.
4. **Some conditions favor Backstage:** its own catalog format, no interface graded, and probably more
   exposure in training. The notes name one cost in all five Seikika runs: the `git-files` connector
   does not emit Group and User, so each agent wrote its own reader. S2 and S3 are results
   about this task, and that gap is a real cost of it.
5. **`acme-live` was removed from Seikika's tree,** while its docs still link to it. The unscored dry
   run that had it took 302 seconds, less than any scored Seikika run, but used more tokens
   (189,922) than any. One run cannot settle whether the removal slowed Seikika.
6. **One catalog, one model, one machine.** The protocol asks for two repositories.

## Required corrections

1. State the result in the README's status line and in `.seikika/benchmarks/setup-ab.yaml`
   (`status`, `ran`, `outcome`, `results`, `adjudicator`, `spread`). Give S2 and S3 as losses beside
   S1, not below it. Leave README §§1–6 as frozen.
2. In `runs.tsv`, note the host commands on s3, s5 and b5, which now have empty notes. Say in the
   results that the usage columns were copied by hand from the runtime's reports.
3. In `friction.md`, say that it is the designer's summary and not the agents' words. Record each
   agent's answer on work outside the container. Those of s1, s2, s4, b1, b2, b3 and b4 are
   missing. Explain s2's extra call, or say it is unexplained. Commit the final messages if they
   still exist.
4. If the comparison page mentions setup, it must say that time was inconclusive and that Seikika's
   agents used more tokens and calls. README "What we do with the answer" promises the first part.
5. For a later round, define "work outside the container", log host commands, and have the harness
   write the usage figures.

**Publication:** I found no token value, credential or personal data in the ten logs. They contain
only the throwaway database password `portal`, which the prompt already publishes.
