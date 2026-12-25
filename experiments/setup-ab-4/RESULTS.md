# Setup A/B, round 4: results (2026-12-25)

**Seikika lost on tokens and tool calls, and won on time**, the primary measure. All ten scored agents, five per product, set up a
portal that passed every check.

| Hypothesis | Seikika at 6f99a703, min / median / max | Backstage 1.58.0, min / median / max | Holm p | Wider range | Label |
|---|---|---|---|---|---|
| **T2, tokens** | 65,546 / 69,985 / 80,888 | 60,108 / 63,500 / 65,419 | 0.024 | 15,342 | **Fails**, Backstage lower |
| **T3, tool calls** | 7 / 9 / 9 | 6 / 6 / 8 | 0.024 | 2 | **Fails**, Backstage lower |
| **T1, wall time (s)**, primary | 61 / 81 / 116 | 184 / 187 / 241 | 0.024 | 57 | **Holds**, Seikika lower |

**We replaced one Backstage run, b4, and that decides two labels.** The host's disk was full, through our own fault, so its app failed to install and its
agent spent calls on making room. The rules, written before the round, do not list a full disk. With b4 scored instead of its replacement, T1 still holds
(Holm p 0.024), and tokens and calls are inconclusive (0.159 each). An agent that designed nothing here
[ruled that the replacement stands](ADJUDICATION.md). It is the worse reading for Seikika. [What happened](DEVIATIONS.md).

## All four rounds

| Round | Tokens | Tool calls | Time |
|---|---|---|---|
| [1](../setup-ab/RESULTS.md) | Seikika lost | Seikika lost | Inconclusive |
| [2](../setup-ab-2/RESULTS.md) | Inconclusive | Seikika lost | Inconclusive |
| [3](../setup-ab-3/RESULTS.md) | Seikika lost | Seikika lost | Inconclusive |
| 4 | Seikika lost | Seikika lost | **Seikika won** |

**Of twelve tests Seikika lost seven, won one, and four were inconclusive.** The product, both guides and the conditions changed between
rounds, so they show no improvement or decline.

**What the win allows us to say:** on this catalog, model and machine, fresh agents with these two guides needed less time with an unreleased
Seikika build whose connectors came from a local stand-in, after three rounds without a win.

The figures for each run are in [results/runs.tsv](results/runs.tsv), with both analyses ([official](results/analysis.json),
[with b4](results/analysis-with-b4.json)). The designer copied time, tokens and calls from the runtime's reports by hand. The
[grades and logs](results/runs) are beside them.

## Where the effort went

From the agents' reports ([notes](results/friction.md)) and the adjudicator's reading of the logs.

Seikika's agents had a running portal and a token 24 to 32 seconds after their first command. Backstage's app first listened after 68 to 74
seconds in the three runs whose log shows it. The rest was the agents' own checks. Removing an entity took Backstage 32 to 38 seconds.

| What cost Seikika's agents calls or tokens | Runs |
|---|---|
| `AGENTS.md`, which the prompt names. It is 29 KB and written for people who change Seikika. Backstage's is 9 KB | 5 of 5 |
| Files from `init` that everyone on the machine could change, because the machine's umask is 0000. The agents looked and ran `chmod` | 3 of 5 |
| A database of its own, made with an npm client because the machine has no `createdb`. The guide allows the existing one | 2 of 5 |
| A check rewritten because PyYAML is missing. Backstage's agents met this too | 2 of 5 |
| The whole of a catalog file with large API definitions printed | 2 of 5 |

After the round, `init` writes files that only the operator and their group can change. When no administrator is named, it also says that the
portal's owner is a group the catalog lacks. No agent has measured their effect.

## Limits

[README §5](README.md) lists the limits set before the run. These matter most to the outcome:

- **This was the fourth test of one question on one catalog**, and Seikika was changed after each of the first three. A further correction for four rounds would put T1 at
  0.095. The frozen bar does not ask for one.
- **Seikika's build is not a release.** Its connectors came from the same machine. T1 would still hold with 75 seconds added to every Seikika run.
- **Backstage's app is created and built, and Seikika's programs are supplied finished**, as a release supplies them. A team that already runs Backstage does not
  meet that difference.
- **T3 depends on single calls.** One more call in b4r would have made it inconclusive.
- Seikika's edits arrive fast only from local disk. A portal that reads GitHub waits for its interval.
- The designer wrote both guides and the change. Every agent had this repository's `AGENTS.md` in its context.
- Nobody but the designer could check the token figures, or the model and effort as launched.
- No web interface or browser sign-in was graded.

## Corrections to the frozen files

The README and harness stay as they were frozen. These statements in them are wrong:

- README §2 and `hostlog.py` say that the host log records every process. It missed no agent call, but it hides the text of six calls in four scored runs. The runtime
  moves a command's text into an environment variable when the command contains `pgrep` or `pkill`. For one call each in b2 and b4r and two in b5, the
  other evidence fits work in the container, but cannot rule out work on the host.
- README §7 says that the designer's line is removed from each host log. Among the scored runs that happened in s3 only.
- README §3 does not say what happens when the host fails in another way, such as a full disk.

## No fifth round

As README §3 says, we plan no fifth round on this task and catalog. A later benchmark uses another catalog, checks free disk space before each run, says
beforehand what a host fault does, and records the text of every host command.
