# setup-ab-4: independent adjudication (2026-12-25)

**Outcome against the bar in [README.md](./README.md) §3: Seikika lost on tokens (T2 fails) and on tool calls (T3 fails). It won on time (T1 holds),
the primary measure.** All ten scored portals passed the grader. The replacement of b4 by b4r stands, and no run is dropped for work outside the
container.

| Hypothesis | Seikika min / median / max | Backstage min / median / max | Exact p | Holm | Wider range | Label |
|---|---|---|---|---|---|---|
| **T1, time (s)**, primary | 61 / 81 / 116 | 184 / 187 / 241 | 0.0079 | 0.0238 | 57 (Backstage) | **Holds** |
| **T2, tokens** | 65,546 / 69,985 / 80,888 | 60,108 / 63,500 / 65,419 | 0.0079 | 0.0238 | 15,342 (Seikika) | **Fails** |
| **T3, tool calls** | 7 / 9 / 9 | 6 / 6 / 8 | 0.0238 | 0.0238 | 2 (both) | **Fails** |

**The b4 decision changes two labels, so both readings must be published.** If b4 is scored in place of b4r, T1 still holds and T2 and T3 are
inconclusive. The official reading is the one with b4r. It is the worse one for Seikika.

The adjudicator is an agent that did not design the experiment, run an arm or change the product. It shares a model vendor and a checkout with the
designer. The designer copied the seconds, tokens and calls by hand. I could bound the seconds and confirm the calls. I could not check the tokens.

## What may be claimed

Any claim states all four rounds together, losses first:

| Round | Tokens | Tool calls | Time |
|---|---|---|---|
| 1 | Seikika lost | Seikika lost | Inconclusive |
| 2 | Inconclusive | Seikika lost | Inconclusive |
| 3 | Seikika lost | Seikika lost | Inconclusive |
| 4 | Seikika lost | Seikika lost | **Seikika won** |

- Over four rounds and twelve tests, Seikika lost seven, won one, and four were inconclusive. It lost on tool calls every time.
- In round 4, Seikika's median was 1.10 times Backstage's for tokens and 1.5 times for calls.
- In round 4, on this catalog, model and machine, fresh agents with these two guides needed less time with an unreleased Seikika build whose
  connectors came from a local stand-in. The medians are 81 and 187 seconds, after three rounds without a win.
- With a guide for the task, both products were set up five times out of five.
- Say in the same place that one Backstage run was replaced because the host's disk was full, and that T2 and T3 would be inconclusive with it.

## What may not be claimed

- "Seikika is faster to set up" without the other three rounds, the two losses and the conditions above.
- That Seikika is cheaper or easier for agents. Tokens and calls say the opposite.
- That anything improved since an earlier round, or that the change under test caused the win. No test compares rounds.
- Anything about a released Seikika, portals that read GitHub, other catalogs, Backstage's own documentation, an existing Backstage app, people,
  sign-in, interfaces or production use.
- That one win in four settles time. Each round's test ignores the other rounds. A further correction for four tests would put T1 at 0.095. The frozen
  bar does not ask for it, but the README warns of a chance of up to about 10% that luck wins one round on a given measure.

## Does b4's replacement stand

**Yes.** The disk was full, the agent did not cause it, and the fault is visible before the agent made any decision that differs from the other
Backstage runs.

| Evidence | What it shows |
|---|---|
| `/srv/sb4/runs/b4/work/create.log` | `ENOSPC: no space left on device, copyfile …` in the link step, then "Failed to create app", after 36.5 seconds |
| b4's command log | The same `create-app` command as b1 and b2. Then `df`, a wait of 30 seconds with `df` in a loop, removal of `node_modules`, a reinstall with hardlinks, two removed dependencies and deleted map files |
| Directory times | The packages of d2, b1, b2 and b3 were deleted between 22:20:37 and 22:21:27, after b4 was graded and before b4r. A Backstage app takes about 2 GB, so the four held about 8 GB |
| Commits | The deviation was committed at 22:21:29 and corrected at 22:22:01. b4r's first command is at 22:22:07 |

The figure of 17 MB is only in the notes and in the deviation. The error in `create.log` does not depend on it.

**The outcome under each reading,** from my own code:

| Reading | T1 | T2 | T3 |
|---|---|---|---|
| **b4r scored (official)** | Holds, Holm 0.0238 | Fails, 0.0238 | Fails, 0.0238 |
| b4 scored, as a literal reading of "only for one of these faults" gives | Holds, 0.0238 | Inconclusive, 0.1587 | Inconclusive, 0.1587 |
| Both scored (not a registered analysis) | Holds, 0.0130 | Inconclusive, 0.1645 | Inconclusive, 0.1645 |
| Neither scored (not a registered analysis) | Holds, 0.0476 | Fails, 0.0476 | Fails, 0.0476 |

**Why b4r is official.** The literal rule supports b4: a run is dropped "only" for the listed faults, and a full disk is not listed. I set that aside
for three reasons. The listed faults are failures of the machine that the agent did not cause, and this is one. Its proof does not use b4's time,
tokens or calls. And b4 measures how an agent makes room on a full disk, which says nothing about either product: four of its 13 calls did only that,
and so did part of a fifth. I would have accepted the same evidence for a Seikika run.

**What speaks against it.** The designer decided after seeing b4's figures. The fault was theirs, and it could hardly hit a Seikika run, which writes
far less. The decision goes against the designer's product, so I see no motive in it, but it is still a rule added after the fact. Anyone who holds to
the literal rule should report one win and two inconclusive results.

**Other runs were not affected by the disk.** The other five Backstage runs created their app without an error in 46 to 51 seconds, b3 among them,
which ran just before b4. The Seikika runs left between 1 and 52 MB. Before b4r, s4, s5 and b5 at least 5 GB was free according to the deviation. The
5.6 GB free now, beside b5's 2.1 GB, agrees with that for b5.

## Work outside the container: no run is dropped

[Round 2's rule](../setup-ab-2/README.md#3-the-bar) says that waiting, and passing the agent's own text into the container, are not work.

| Run | What ran on the host besides `docker exec` | Whose | Decision |
|---|---|---|---|
| s1 | One runtime wrapper with hidden text at 21:59:01, 11 seconds before the first container command | Not one of the agent's nine calls, which are all accounted for. Probably the designer's | Keep |
| s2 | `sleep 5` between two `docker exec` commands | The agent's | Keep. Waiting is not work |
| s3 | Nothing | | Keep |
| s4 | `sleep 45` before a `docker exec` | The agent's | Keep. Waiting is not work, and the 45 seconds count in its time |
| s5 | `sleep 15`, by its own report. The text is hidden in the host log. The container log has a gap of 15 seconds at that place | The agent's | Keep, for the same reason |
| b1 | `gh pr view` for the designer's branch at 22:02:42 | The runtime's or the designer's. b1's own call was still running, and its six calls are all accounted for | Keep |
| b1 | `cat` of a heredoc into `docker exec`, twice | The agent's own text | Keep |
| b2, b3, b4, b4r, b5 | Nothing visible. b2 and b4r have one hidden call each, and b5 has two | See below | Keep |

Dropping s4 and s5 without replacing them would leave three Seikika runs, and every hypothesis would be inconclusive. No reading of the rule asks for
that.

**The new host log misses no agent call, but it hides the text of six.** Its calls agree with all ten reported figures and with b4's. Round 3's gap is
closed in that sense. But in seven places it holds only the runtime's wrapper, which refers to a variable, `__CLAUDE_CC_COMMAND_TEXT`, in place of the
command. I reproduced this: the runtime does it when a command contains `pgrep` or `pkill`, and the same command without that word is logged in full.

| Hidden call | What the other evidence shows |
|---|---|
| s1, 21:59:01 | Nothing. It is not among the agent's calls |
| s5, 22:29:57 and 22:30:21 | The container log has the full text of the three commands inside, two of which use `pgrep` |
| b5, 22:31:58 | The build log, start script and token were written in the container's directory at that time |
| b5, 22:34:13 | The container log has one of its two commands, with `pgrep`. The app log has requests from `node` and from curl 8.14.1. The host has curl 8.5.0 |
| b2, 22:07:34 | The app log has the three requests of a check in Node at that second |
| b4r, 22:25:03 | The app log has requests from curl 8.14.1 at that second |

I found no sign of host work in these calls. For b2, b4r and b5 I cannot prove that there was none, because the script went in through standard input
and is in neither log.

The log also misses very short processes, as its text says. The designer's `next.sh` line reached the raw log of only one scored run, s3, and was
removed there as README §7 describes. The published logs of the other runs equal the raw ones.

## Checks

| Check | Result |
|---|---|
| Freeze | Since `76dbf0ee`, the only changes in the four experiment directories are `DEVIATIONS.md`, `results/runs.tsv` and new files under `results/`. That commit only wraps one line of `hostlog.py` from the freeze at `149754ea`. `render.py --check` passes |
| Order | First container commands, UTC: s1 21:59:12, b1 22:01:06, b2 22:04:43, s2 22:08:09, s3 22:09:42, b3 22:11:02, b4 22:14:28, b4r 22:22:07, s4 22:27:00, s5 22:29:17, b5 22:30:59. This is S B B S S B B S S B with b4r in b4's place |
| Overlap | None. Each machine was laid out after the previous run's grade was written |
| Load | I found no build or commit during a scored run. The host has four cores, and its load was below 1 when I looked. An event listener from 21:46 was left over. It only waits |
| Order effects | The arms alternate, and time does not drift: Backstage 187, 184, 187, 241, 212, Seikika 93, 72, 61, 116, 81. The two slowest of each arm come late. b4r and s4 each chose to sleep 45 seconds, which explains most of that |
| Statistics | My own rank-sum code over all 252 splits matches `analysis.json` and `analysis-with-b4.json` |
| Grades | All files show six true checks, nothing missing or wrong, and refusals of 401. Edits appeared after 3 seconds in every Seikika run and after 3 to 15 in Backstage's, against a limit of 300 |
| Backstage version | `backstage.json` says 1.58.0 in every run |
| Seikika version | The CLI archive unpacks to the program built in a clean checkout of `6f99a703`, by checksum after stripping. All five `seikika.lock` files name the same three connector archives, with the checksums in `programs.sha256` |
| Materials | Seikika's source equals `6f99a703` except for what README §2 and `prepare.sh` remove. Backstage's differs from round 1's only in the added guide and two links. Backstage's prompt equals round 3's. Every run got the same truth file |
| Leaks | No visible command in a scored run names this repository, the harness, the grader, the truth file or project memory. In both arms the only documentation visibly opened was `AGENTS.md` and the guide. No source file names an earlier round's directory |

**The seconds are plausible.** Each figure exceeds the time from the first to the last container command by 14 to 18 seconds, except s1 (32) and b4r
(58), whose last commands contain fixed sleeps of 16 and 45 seconds. Each is also shorter than the time from laying out the machine to grading. T1
would hold even with every Seikika run at its upper bound (at most 154) and every Backstage run at its lower one (at least 170).

**The calls are confirmed** by the host log in every run. **The tokens cannot be checked.** Nothing on disk records them.

## How much depends on single runs and conditions

| Hypothesis | How firm it is |
|---|---|
| T1 | Firm. Seikika was faster in 25 of 25 pairs, and its slowest run is 68 seconds below Backstage's fastest. No single run removed changes the label |
| T2 | Seikika used more in 25 of 25 pairs, but the arms almost touch: s5 has 65,546 and b5 has 65,419. One swapped pair would not change the label. Scoring b4 would |
| T3 | The weakest. If b4r had made nine calls in place of eight, or s3 or s4 six, it would be inconclusive. It passes at 0.0238 only because T1 and T2 passed first, so Holm no longer multiplies it |

No label changes when any one scored run is left out, though Holm then rises to 0.0476 for all three. Leaving out both s4 and s5 makes all three
inconclusive.

| Favors Seikika | Favors Backstage |
|---|---|
| Finished programs are supplied, while Backstage is created and built | Its npm and Yarn caches are warm |
| The connectors come over loopback | Its machine downloads almost nothing, while Seikika's fetches a package and OpenFGA from GitHub |
| Every agent has Seikika's `AGENTS.md` in its context | The catalog is Backstage's own format and sample |
| The catalog is on local disk, where Seikika sees edits fastest | `processingInterval` is 10 seconds, far below the default |
| Seikika was changed after each round on this same task | The model has probably seen much more Backstage. No interface is graded |

**The stand-in does not explain T1.** The three connector archives are 6.6 MB together. Adding 75 seconds to every Seikika run would still leave T1
holding, and s1's whole call with `install`, `validate` and `connector records` took about 6 seconds. A slow network or a refused download would be
another matter.

**Backstage's installation does not explain all of it either.** Without `create-app` (46 to 51 seconds) and about 10 seconds for the build, every
Backstage run is still slower than every Seikika run. That sum is not a test of an existing Backstage app, which nobody ran.

## Where the time, tokens and calls went

**Backstage's time.** The app first listened 68 to 74 seconds after the first command in the three runs whose log shows it. The change tests took most
of the rest. Removals were slowest, at 32 to 38 seconds by the agents' reports. Four runs slept 20 or 25 seconds after the first start, although the
guide has a readiness command. b5's script for that step is hidden. b4r also slept 45 seconds at the end. All five tested a restart.

**Seikika's time.** The portal ran and the token existed 24 to 32 seconds after the first command. The rest was the agents' own checks. All five
tested a change and a restart. s4's 45 seconds of sleep make it the slowest.

**Seikika's calls and tokens.** The runtime gives no figure per call, so I cannot say what each cause cost.

| Cause | Runs |
|---|---|
| The first call or two read `AGENTS.md` in part (6,000 to 15,000 of 29,416 bytes) and a guide of 10,573 bytes. Backstage's are 8,807 and 6,393 bytes. By the notes, four agents said that `AGENTS.md` did not help, and s1 called it long | 5 of 5 |
| Calls about who may write `portal/`. The machine's umask is 0000, so `init` made its files writable by everyone, and the agents looked and ran `chmod` | s2 (2 calls), s4 (1), s5 (2). s1 and s3 left the folder writable, and s1 its token file too |
| A database of its own, made with an npm client because the machine has no `createdb` | s2, s5 (2 calls) |
| A checker written again in Node because PyYAML is missing | s1, s3 |
| All of `platform/catalog-info.yaml` printed, 56,582 bytes. s2 has the highest token figure of the ten | s2, s4 |

No agent ran `init` twice to see its choices, unpacked more than one archive, or visibly opened a second page of documentation. Those were causes in
round 3. This describes the logs and is not a comparison of the rounds.

**Backstage's calls.** The agents put the build, start and first check in one call, and the change and restart tests in another. b4r's two more calls
went to a second checker and a last wait.

## Fit audit

- Both guides nearly give the answer. A Backstage agent changes one path in the configuration, and b1 and b4r cut the rest out of the guide by script.
  A Seikika agent gives `init` the path and `--org-from org`, which the guide's example already names, and uses the same port and address. The round
  measures following instructions.
- The product change looks general. `install` fetches what a machine lacks, for any portal. I searched the source of `init` and `install` for the
  harness's port, paths and test names and found none. I did not review the code beyond that. It was chosen because this same task showed the gap.
- The win rests on a design difference that the task rewards: finished programs against an app that is generated and built. That difference is real,
  and a team with a running Backstage does not meet it.

## Statements in the frozen files that turned out wrong

1. **README §2 says that the host log "logs every process", and `hostlog.py` says "whatever it looks like".** It logs that a command ran, but not its
   text when the command contains `pgrep` or `pkill`. That concerns six agent calls in four scored runs.
2. **README §7 says that lines with `next.sh` are removed from each host log.** Among the scored runs this happened in s3 only.
3. **README §3 lists the faults that drop a run, and leaves out a full disk.** The harness does not check free space before a run.

README §6 expected that T3 would probably not be won and might be lost. It also read the practice runs as less time, and more tokens and calls, for
Seikika. Both were right.

`DEVIATIONS.md` is not frozen, but two sentences in it are loose. It speaks of "six earlier runs" on the disk. There were eight, with the practice
runs, and the space was held by four Backstage apps: d2, b1, b2 and b3. It also says that replacing b4 "can only" leave Seikika's result the same or
worse. That came true, but b4r could have been slower or costlier than b4.

## What I could not verify

- **Tokens,** and the prompts as sent, the model, the effort setting and the agents' final messages. The notes are the designer's summary of those
  messages.
- **The hidden scripts** of b2, b4r and b5, and who ran the hidden command before s1.
- **The output of commands.** The logs hold commands only, so the free space over time is known only from the notes and the deviation.
- **Later requests to the stand-in.** Its log is overwritten at each run. The lock files show that the installs succeeded with the right archives.

## Required corrections

1. Publish T2 and T3 as losses, first, then T1, in one table with rounds 1 to 3. Do not use a word of improvement.
2. Give both readings of b4 beside the table, and say which labels change.
3. Name the unreleased build and the local stand-in in the sentence that states the time result.
4. Correct what the text of `hostlog.py` says about hidden commands before anyone uses it again. Reading each process's environment would show them.
5. Correct the count of earlier runs in `DEVIATIONS.md`, by an added note.
6. Add a check of free disk space to the harness, and a rule for host faults, before any later benchmark.
7. Add the `.seikika/benchmarks/` entry with the labels, the spread, both readings and this adjudication. There is none for this round yet.
8. Keep the promise in README §3: no fifth round on this task and catalog.
