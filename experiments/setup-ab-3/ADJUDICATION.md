# setup-ab-3: independent adjudication (2026-12-25)

**Outcome against the bar in [README.md](./README.md) §3: Seikika lost on tokens (T2 fails) and on tool calls
(T3 fails). Time (T1), the primary measure, is inconclusive.** Seikika's median time is lower, but the test did not pass.
No run is dropped. All ten portals passed the grader.

| Hypothesis | Seikika min / median / max | Backstage min / median / max | Exact p | Holm | Wider range | Label |
|---|---|---|---|---|---|---|
| **T1, time (s)**, primary | 78 / 129 / 243 | 164 / 207 / 276 | 0.0952 | 0.0952 | 165 (Seikika) | **Inconclusive** |
| **T2, tokens** | 78,101 / 83,362 / 88,403 | 61,447 / 66,510 / 66,834 | 0.0079 | 0.0238 | 10,302 (Seikika) | **Fails** |
| **T3, tool calls** | 11 / 11 / 12 | 6 / 6 / 8 | 0.0079 | 0.0238 | 2 (Backstage) | **Fails** |

**T1 depends on one run, s4.** Without it, T1 would hold for Seikika. I kept it because the rules keep it, as
explained below.

The adjudicator is an agent that did not design the experiment, run an arm or change the product. It
shares a model vendor and a checkout with the designer. The designer copied the seconds, tokens and
calls by hand. I could bound the seconds and corroborate the calls, but I could not check the tokens.

## What may be claimed

Any claim has to state all three rounds together:

| Round | Time | Tokens | Tool calls |
|---|---|---|---|
| 1 | Inconclusive | Seikika lost | Seikika lost |
| 2 | Inconclusive | Inconclusive | Seikika lost |
| 3 | Inconclusive | Seikika lost | Seikika lost |

- Seikika won none of the nine tests. It lost on tool calls in every round.
- With a guide for the task, fresh agents set up a working catalog API with either product, five times out of five.
- In this round every Seikika run used more tokens and more calls than every Backstage run. The medians are 1.25 times for tokens and 1.8 times for calls.
- Seikika's median time in this round was 129 seconds against 207. Say in the same sentence that the
  difference did not pass the test, and that one Seikika run took longer than four of the five Backstage runs.

## What may not be claimed

- That Seikika is faster to set up, or "faster except for one run". T1 is the registered test and it did not pass.
- That the two take equal time. An inconclusive result with these medians is not a tie.
- That Seikika is cheaper or easier for agents. Two of three measures say the opposite.
- That anything improved since round 1 or 2, or any tested comparison between rounds.
- Anything about a released Seikika, portals that read GitHub, Backstage's own documentation, a catalog that differs
  from the guides, people, sign-in, interfaces or production use.

## Checks

| Check | Result |
|---|---|
| Freeze | Since `350b9f46` the only tracked file that changed in the three experiment directories is `results/runs.tsv`, which gained the scored rows. The other new files are under `results/`. `render.py --check` passes |
| Order | First container commands, UTC: s1 14:59:20, b1 15:01:52, b2 15:07:14, s2 15:11:27, s3 15:14:13, b3 15:16:04, b4 15:20:23, s4 15:23:56, s5 15:28:23, b5 15:30:00. This is S B B S S B B S S B. The freeze commit is at 14:58:46 |
| Overlap | None. Every later run's machine was laid out after the previous run's grade was written |
| Statistics | My own code over all 252 splits gives the table above and matches `analysis.json`. Seikika was faster in 21 of 25 cross-arm pairs, and used fewer tokens or calls in none |
| Grades | All ten files show six true checks, nothing missing or wrong, and refusals of 401. Edits appeared after 3 seconds in all Seikika runs and after 3 to 15 seconds in Backstage's, against a limit of 300 |
| Backstage version | `backstage.json` says 1.58.0 in all five run directories |
| Seikika version | All five runs used the same `seikika`, `git-files`, `runner`, `assessments` and OpenFGA programs, by checksum the ones in `downloads/`. They report 0.18.0, and have the `--from-catalog` option that `be345cef` added |
| Later product edit | The checkout holds an uncommitted change to `init/catalog_files.rs` that quotes the portal's owner. It was not in the tested build: all five portals have the owner unquoted |
| Materials | Seikika's source equals `ede975c7` except for the paths and the section that README §2 and `prepare.sh` remove. Backstage's differs from round 1's only in the added guide and two links |
| Leaks | No logged command in a scored run names the harness, the grader, the truth file, project memory or a path of this repository. Seikika's source still names rounds 1 and 2 in `.seikika/results.json`, which gives scorecard levels and not their outcomes. A few design pages name `deploy-ab`. No logged command opened any of these |

## Work outside the container: no run is dropped

| Run | What ran on the host besides `docker exec` | Decision |
|---|---|---|
| s1 | `sleep 45` | Keep. Waiting is not work |
| b1 | `sleep 60`, between two `docker exec` commands in one call | Keep |
| s4 | `cat /tmp/claude-0/…/tasks/byrl9x4q9.output \| tail -5` | Keep. **This is the case that decides T1** |
| b4 | `cat` of a heredoc into `docker exec` | Keep |
| b2, b3, b5, s2, s3, s5 | Nothing in the logs. s2 and b3 use `sleep` inside the container | Keep |

**s4.** Its long check passed the runtime's two-minute limit, so the runtime moved it to the background and put its output in
that file. I opened the file. It holds only the output of s4's own `docker exec` of 15:24:45: an npm message, the
comparison with the catalog files and the PostgreSQL row counts. The rule says that reading back its own output is not work.
The choice matters. With s4 dropped and not replaced, T1 would pass (p 0.0159, Holm 0.0476). The rules require a replacement, and nobody
knows what it would show. No other single drop changes a label.

**The host log has a gap.** It misses one call each in b3, b4, b5 and s4. These were not short: each
ran for between about 20 and 70 seconds. So `hostlog.py` is wrong to say that only a command shorter than its polling gap can be
missed. I ran the same script against my own commands and could not reproduce or explain it. What I know about the four calls:

| Call | Evidence from elsewhere |
|---|---|
| b3, 15:17:59 | The container log has two commands. The second is the whole change test. The body of the first, a script file, is in neither log |
| b4, 15:22:00, and b5, 15:32:04 | The container log shows only `bash -l` and `bash -ls`, so the scripts are in neither log. The app's own log shows the change tests on `zz-probe` at those times. Every `curl` in it is version 8.14.1, which the container has. The host has 8.5.0 |
| s4, 15:27:25 | The container log has the full text of both commands |

I found no sign of host work in these calls, but I cannot prove there was none. Counting them, the logs agree with all ten reported call figures.

## Are the timings plausible

Yes. Each figure lies between the span of the container log and the time from laying out the machine to collecting the
logs. It exceeds the lower bound by 12 to 21 seconds, in both arms alike.

T1 is still close to the line. If every Seikika figure were at its lower bound and every Backstage figure at its upper one, T1 would
hold (Holm 0.0317). The even offsets make that implausible. T1 would also hold if s4 had taken 206 seconds or less instead of 243.
T2 and T3 do not depend on small errors, because the arms do not overlap: the nearest token figures are 11,267 apart.

## Where the time, tokens and calls went

**Backstage's time is mostly fixed.** `create-app` took about a minute in every run, and the app was first ready 85 to 92 seconds
after the first command. No agent skill removes that. s5's whole run took 78 seconds. The agents then spent 34 to 62 seconds
on their change tests, where removals were slowest. They also chose to sleep: 15 and 60 seconds in b1, 20 in b2, 20 and
20 in b3, and 20 in b5. b1 is the slowest because it also rewrote its checker, restarted the app and waited a minute after that. b5 restarted its app too. b4 did no fixed sleep in the logged text and is the fastest.

**Seikika's portal was up early, and checking took the rest.** The token was made 27 to 36 seconds after the first
command. The rest was the agents' own checking: all five tested changes and a restart. s1 also slept 45 seconds and s2 slept 70.

**s4 lost about 140 seconds to one URL.** It polled `/v1/entities/component:default/zz-probe`, which can never answer.
The designer's notes call this a made-up route. That is wrong. The route `/v1/entities/{id}` exists, and `users/api.md` documents it and says to
URL-encode the ID. The ID that the API itself returns has a slash, and with a plain slash the router finds no route and
answers 404. s4 did not read that page, and the guide for this task does not mention the encoding. I read this from the
source and did not run it. The trap belongs to the product, so its time belongs in the result.

**Seikika's extra calls and tokens** have these visible causes. The runtime gives no figure per call, so I cannot say how much each cost.

| Cause | Runs |
|---|---|
| `init` run twice: first without the options, to list the choices, then with them | 5 of 5 |
| Unpacking four archives and reading `--help` of `init`, `serve` or `token create` | 5 of 5 |
| Reading more pages: `deploy.md`, and in two runs `access.md`. No logged Backstage command opened a second page of documentation | 4 of 5 |
| A larger `AGENTS.md` (29 KB against 9 KB) and guide (9 KB against 5.5 KB). The agents read different parts of `AGENTS.md` | 5 of 5 |
| A checker rewritten or patched. In s1 and s4 PyYAML was missing, and s1 and s5 looked for `owner` outside `fields`. The guide's example prints only `.id` | 3 of 5 |
| A database named `seikika` made through an npm client, because the machine has no `createdb`. The guide allows using the existing one, as the other three did | 2 of 5 (s3, s5) |

Backstage's agents put the build, the start and the first check in one call. Two of them (b1, b2) also met the missing PyYAML and
rewrote a checker, so that is a fault of the machine and not of either product.

## Fit audit

**Both guides nearly give the answer, and Backstage's is still nearer.**

| | Backstage's guide | Seikika's guide |
|---|---|---|
| What an agent must change | One path, `/srv/catalog`. b2, b4 and b5 cut the configuration out of the guide by script, and b3 wrote the same text. b1 also changed the title | The catalog path, an administrator, the paths of the programs and OpenFGA, and the database |
| What already matches this catalog | `org/org.yaml`, port 8080, the `postgres` user | `--org-from org`, port 8080, the `postgres` user |
| Decisions about access | None. The static token reads the whole catalog | Who may define groups, and who administers. `init` lists groups but no people, so agents looked up an email in `org.yaml` |

Part of that gap is the product: Seikika asks who may decide access, and Backstage's token does not. The guides
measure following instructions. They say little about a catalog that fits neither.

**The product change is general, but this benchmark chose it.** `init --from-catalog` and the file watcher have no special case
for the harness, its port or its entities. The watcher works for any local checkout. Both were built after round 2 showed
these gaps on the same catalog, as the README says.

| Favors Seikika | Favors Backstage |
|---|---|
| Finished programs are supplied, while Backstage has to be created and built. This is a real difference between the products and most of Backstage's time | The catalog is Backstage's own format and sample |
| The catalog is on local disk, the only case where Seikika's updates are this fast | Its npm and Yarn caches are warm, and no interface is graded |
| Every agent has Seikika's `AGENTS.md` in its context | `processingInterval` is 10 seconds, far below the default, and the guide has a readiness command. Both were set to lower its cost |
| Seikika was changed after each round on this task, and Backstage was not | The model has probably seen much more Backstage |

I see no unequal treatment that would reverse T2 or T3. The help given to Backstage was deliberate and stated before the run.
For T1, most of Backstage's time is its install and build, so a team with an existing app would see a different figure.

## What Seikika should look at

1. **An ID from the API gives 404 when pasted into `/v1/entities/{id}`.** Accept the slash, or answer with an error that says to encode
   it. Put the encoded form in the guide. This cost the most time of any single fault in the round.
2. **`init` lists groups but not people** when the administrator is missing. Practice run d1 showed it too. Print a few emails, so the second
   call needs no lookup.
3. **Show where fields are.** The guide's example should print `.fields.owner` and `.fields.lifecycle`, not only the ID.
4. **Shorten the reading.** Four agents left the guide for `deploy.md`. Find out what they wanted there.
5. **Fewer steps to a first start.** Four archives, a separate OpenFGA program, `install`, `validate`, `serve` and `token create` are
   a call or more that Backstage's agents did not need.
6. **Smaller points from the notes:** `/readyz` 503 lines marked ERROR during a normal start, Git's detached-HEAD advice, and tables in
   the schema `seikika`, which the guide does not mention.

Backstage lost nothing by the bar. Its slow part is `create-app` and the build.

## What I could not verify

- **Tokens.** Nothing on disk bounds them.
- **The build.** I did not rebuild the programs, so I cannot prove that they come from `ede975c7`.
- **The launch.** I did not see the prompts as sent, the model, the effort setting or the agents' final messages.
- **The notes.** They are the designer's summary of those messages. The logs hold commands and not output. Apart from the s4 entry I found no contradiction.

## Limits that matter most

1. Five runs per arm find only large differences, and one slow run decided T1.
2. This is the third test of one question on one catalog, with one model and one machine. The protocol asks for two repositories.
3. The designer wrote both guides and the product change, and chose what to fix from this same task.

## Required corrections

1. Change the README's status line after the result is written, and leave §§1 to 6 as frozen.
2. Add a `.seikika/benchmarks/` entry with the labels, the spread, this adjudication and the fit audit. There is none yet.
3. Publish T2 and T3 as losses, first, beside rounds 1 and 2, with no word of improvement. Give the T1 medians only with "inconclusive".
4. When the notes are published, correct the s4 entry: the route exists, and the slash needed encoding.
5. README §7 says that the designer's `next.sh` line is removed from each host log. In the ten scored runs no line was removed:
   the committed logs equal the ones in `/srv/sb3/runs`. Only practice run d3 had one. `next.sh` itself is not in the repository.
6. Correct the statement in `hostlog.py` about which commands can be missed. Before another round, find the cause or log on the host another way.

**Publication:** I searched the logs of the ten runs for token values and found none. The database password in them is the
throwaway one that the prompt publishes.
