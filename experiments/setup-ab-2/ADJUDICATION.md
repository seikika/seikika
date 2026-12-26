# setup-ab-2: independent adjudication (2026-12-25)

**Outcome against the bar in [README.md](./README.md) §3: Seikika lost on tool calls (R3 fails). R1 (time)
and R2 (tokens) are inconclusive, and in both Seikika's median is the worse one. Nothing went in Seikika's favor.
No run is dropped.** All ten portals passed the grader.

| Hypothesis | Seikika min / median / max | Backstage min / median / max | Exact p | Holm | Wider range | Label |
|---|---|---|---|---|---|---|
| **R1, time (s)**, primary | 467 / 575 / 741 | 284 / 334 / 540 | 0.0556 | 0.0635 | 274 (Seikika) | **Inconclusive** |
| **R2, tokens** | 75,951 / 87,262 / 101,899 | 63,919 / 65,647 / 79,022 | 0.0317 | 0.0635 | 25,948 (Seikika) | **Inconclusive** |
| **R3, tool calls** | 12 / 14 / 18 | 6 / 6 / 6 | 0.0079 | 0.0238 | 6 (Seikika) | **Fails** |

The adjudicator is an agent that did not design the experiment, run an arm or change the product. It
shares a model vendor and a checkout with the designer. The designer copied the seconds, tokens and
calls by hand. I could bound the seconds and corroborate the calls, but I could not check the tokens.

## What may be claimed

- With a guide for the task, fresh agents set up a working catalog API with either product, five times out of five.
- Seikika's agents used more tool calls: a median of 14 against 6, and every Seikika run used more than every Backstage run.
- No significant difference in time or tokens was shown. Say in the same place that Seikika's medians
  were higher, 1.7 times for time and 1.3 times for tokens.

## What may not be claimed

- That Seikika is faster, cheaper or easier to set up, or that the two are equal. An inconclusive
  result with these medians is not a tie.
- That Backstage was shown to be faster or to use fewer tokens. Neither test passed.
- That anything improved since round 1, or any tested comparison between the rounds. The numbers may only be set side by side.
- Anything about a released Seikika, Backstage's own documentation, a catalog that differs from the guides, people,
  sign-in, interfaces or production use.

## Checks

| Check | Result |
|---|---|
| Freeze | The commit after `fbdca81e` only adds or extends files under `results/`. The README, prompts, guides, harness, `proposals.json` and the round 1 files this round uses are unchanged. `render.py --check` passes |
| Order | First container commands, UTC: s1 11:39:39, b1 11:50:54, b2 11:56:30, s2 12:02:54, s3 12:12:39, b3 12:23:54, b4 12:33:31, s4 12:43:16, s5 12:53:25, b5 13:07:47. This is S B B S S B B S S B. The freeze commit is at 11:39:27, and s1's directory was made one second later |
| Overlap | None. Every later run's directory was made after the previous run's grade was written |
| Statistics | My own code over all 252 splits gives the table above. It matches `analysis.json`. Seikika was faster in 3 of 25 cross-arm pairs, used fewer tokens in 2 and fewer calls in none |
| Grades | All ten files show six true checks, nothing missing or wrong, and refusals of 401. Edits appeared after 3 to 102 seconds, against a limit of 300 |
| Backstage version | `backstage.json` says 1.58.0 in all five run directories |
| Seikika version | All five runs used the same `seikika` and `git-files` programs, by checksum the ones in `downloads/`. The connector holds text that `d9ccb4c3` added. The source tree equals commit `7c65aa84` except for the paths README §2 removes |
| Materials | Backstage's source differs from round 1's only in the added guide and its two links |
| Leaks | No host or container command in a scored run names the harness, the grader, the truth file, project memory or a path of this repository |

## Work outside the container: no run is dropped

I removed the quoted arguments and heredocs of each host command and read what was left for the host to run.

| Run | What ran on the host besides `docker exec` | Decision |
|---|---|---|
| s1 | `sleep 150` | Keep |
| b1 | Nothing in the log. It missed one short call, which the container log shows as `ps`, `pgrep`, `curl` and `ls` inside the container | Keep |
| b2 | `cat <<'OUTER' \| docker exec … > /tmp/bs.out 2>&1; tail -40 /tmp/bs.out`, then `rm -f /tmp/bs.out` | Keep. This is the closest case. The file held only the output of the agent's own `docker exec`, and §3 allows reading that back |
| s2 | Nothing | Keep |
| s3 | `sleep 5` and `sleep 150`. The log also has 22 copies of `cd /work; g(){ curl …`, which look like requests to the portal from the host | Keep. The copies are subshells of the polling loop inside the container: their text is exactly the argument of the `docker exec` at 12:13:18, and the host has no `/work` |
| b3 | `sleep 5`, and `cat` of a heredoc into `docker exec` | Keep |
| b4 | `sleep 45` | Keep |
| s4 | `cat > /dev/null` of an empty heredoc | Keep |
| s5 | `sleep 5` and `sleep 3` | Keep |
| b5 | `sleep 60` | Keep |

The host log can miss short commands. The reported calls equal the calls I count from the two logs
in all ten runs, so if those figures are right, no call is hidden. The uncut b3 and s5 logs in `/srv/sb2`
each differ from the committed ones by one line, the designer's own note-taking command.

Dropping any one run would leave R1 inconclusive and R3 failed. Dropping b3 would turn R2 into a loss
for Seikika. No other single drop changes R2.

## Fit audit (P5)

**The product change is not shaped to the harness.** The connector reads Backstage's published format, and its
rules about who may define groups (`orgFrom`, the last good membership, conflicts between repositories) serve
teams that this task never tests. The code has no special case for the harness, its port or its catalog's entities. One unit test uses the path
`org/org.yaml`, which this catalog also has, and it changes no behavior. The second commit
fixes a restart fault that affects any portal on PostgreSQL.

Three points belong beside that:

- Both commits answer trouble seen in this benchmark: round 1 for the connector, and practice run d1 for the
  restart fix and the guide's sentence about having no PostgreSQL client. The README says so.
- The guide's `orgFrom: [org]` matches this catalog's `org` directory. It is an ordinary name, but it saved each agent an edit.
- This task showed the gap, so it could not show an advantage elsewhere.

**The guides favor Backstage on fit.** Its guide already has port 8080, `org.yaml`, the `postgres` user and
a token that reads the whole catalog. An agent changes the catalog path. Seikika's agents also
had to add `org.yaml` to `paths`, replace a group that does not exist, find a person's email and work around
`createdb`. Three of the five changed the permission setup beyond the guide, and s2, s4 and s5 each
replaced a policy that was already serving.
Part of that is the product: Seikika's shared mode needs a policy and an identity, and Backstage's static token does not.

Two things in the guides work the other way or explain the time:

- **All five Backstage agents used the optional module**, which the task does not need. It adds a file, two
  packages and more configuration. Practice run d4 had shown this before the freeze. The main route was
  never measured with an agent, so Backstage's cost here is probably overstated.
- **Seikika's guide sets `freshness` to two minutes, and Backstage's sets a one-minute interval.** Each Seikika
  run spent about six minutes on its first add, edit and remove check, and s5 repeated part of it. b1, b2 and b5
  spent about two minutes. Much of R1 is this wait. It is a real cost of the setup as documented, and not evidence about
  how hard the rest is.

## Corrections to `friction.md`

The logs contradict the first s4 line. s4 first gave `user:default/frank.tiernan` a `reader` relation, with the
comment "not an administrator". It corrected the id to an email **before** the first server start. Only the later change
from `reader` to `admin` replaced a served policy. So "Named the administrator" and "Both needed policy
replacement" are wrong. The s2 entry, which reads much the same, is right.

I found no other contradiction. The logs hold commands and not output, so I could not check statements such as
"35 false differences", or that two saved outputs were never opened, beyond finding no command that opened them.

## What I could not verify

- **Seconds.** The container log gives a lower bound, and the time between making the run directory and
  collecting the logs gives an upper one. Every figure lies inside, and exceeds the lower bound by 14 to
  19 seconds. The bounds are 28 to 53 seconds apart. If every Seikika figure were at its upper bound and
  every Backstage figure at its lower one, R1 and R2 would both fail (Holm 0.0476). The even 14 to 19 seconds makes
  that implausible, but R1 is close to the line.
- **Tokens.** Nothing on disk bounds them. R2 is also close: it is inconclusive because s1 and s3 are below b3.
  One wrong figure among those three could make it a loss.
- **Calls.** The logs agree with all ten figures. The arms do not overlap, so R3 does not depend on a small error.
- **The build.** I did not rebuild the programs, so I cannot prove that they come from `7c65aa84`.
  The checksums show only that all five runs used the same ones.
- **The launch.** I did not see the prompts as sent, the model, the effort setting or the agents' final messages.

## Limits that matter most

1. Five runs per arm find only large differences. Round 1's README gives the size, and this round inherits it.
2. One catalog, one model and one machine. The protocol asks for two repositories.
3. The designer wrote both guides and the product change. Every agent had Seikika's `AGENTS.md` in
   context. That should favor Seikika, which lost anyway.
4. s3 used the mapping package from the source tree and not the one at `v0.17.0`, so the README's
   statement about the package holds for four of the five Seikika runs.

## Required corrections

1. Change the README's status line, which still says "not run", and leave §§1 to 6 as frozen.
2. Add a `.seikika/benchmarks/` entry for this round with the labels, the spread, this adjudication and the fit
   audit. There is none yet. Give R3 as a loss.
3. Put this result beside round 1's on the comparison page, as the README promises, with the loss first and no
   word of improvement.
4. Correct the s4 entry in `friction.md`.
5. State beside the result that every Backstage agent took the longer, optional route.
6. In a later round, have the harness write the usage figures.

**Publication:** I found no token value or credential in the ten runs' logs beyond the throwaway database password that the prompt publishes.
