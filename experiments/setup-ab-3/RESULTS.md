# Setup A/B, round 3: results (2026-12-25)

**Seikika lost on tokens and tool calls.** Time, the primary measure, was inconclusive, with Seikika's median the lower
one. All ten agents, five per product, set up a portal that passed every check.

| Hypothesis | Seikika at ede975c7, min / median / max | Backstage 1.58.0, min / median / max | Holm p | Wider range | Label |
|---|---|---|---|---|---|
| **T1, wall time (s)**, primary | 78 / 129 / 243 | 164 / 207 / 276 | 0.095 | 165 | Inconclusive |
| **T2, tokens** | 78,101 / 83,362 / 88,403 | 61,447 / 66,510 / 66,834 | 0.024 | 10,302 | **Fails**, Backstage lower |
| **T3, tool calls** | 11 / 11 / 12 | 6 / 6 / 8 | 0.024 | 2 | **Fails**, Backstage lower |

Inconclusive does not mean equal, and it does not mean faster. One Seikika run took longer than four of the five
Backstage runs. Every Seikika run used more tokens and calls than every Backstage run. An agent that designed nothing here
[applied the bar](ADJUDICATION.md) and dropped no run.

## All three rounds

| Round | Time | Tokens | Tool calls |
|---|---|---|---|
| [1](../setup-ab/RESULTS.md) | Inconclusive | Seikika lost | Seikika lost |
| [2](../setup-ab-2/RESULTS.md) | Inconclusive | Inconclusive | Seikika lost |
| 3 | Inconclusive | Seikika lost | Seikika lost |

**Seikika has won none of nine tests.** The product, both guides and the conditions changed between rounds, so they show no
improvement or decline.

The figures for each run are in [results/runs.tsv](results/runs.tsv). The designer copied time, tokens and calls from the runtime's
reports by hand. The [grades and command logs](results/runs) are beside them.

## Where the effort went

From the agents' reports ([notes](results/friction.md)) and the adjudicator's reading of the command logs.

Backstage's app was first ready 85 to 92 seconds after the first command, and most of that is creating and building it. Seikika's agents had a token after
27 to 36 seconds, and spent the rest on their own checks. The extra calls and tokens have these visible causes:

| Friction | Seikika runs |
|---|---|
| `init` ran twice: once to list the choices, once with them. It lists groups but no people, so agents looked up an email in `org.yaml` | 5 of 5 |
| Four archives to unpack, and `--help` to read | 5 of 5 |
| `deploy.md` or `access.md` read besides the guide | 4 of 5 |
| The guide's example prints only IDs, so a check looked for `owner` outside `fields` | 2 of 5 |
| `GET /v1/entities/component:default/zz-probe` answers 404, because the slash must be encoded. The API page says so, but the guide for this task does not. The agent polled it for about 140 seconds | 1 of 5 (s4) |

After the round, `init` lists people, the guide's example prints owners, and the 404 says how to write the ID. No agent has
measured their effect. The archives and the extra pages stay as they are.

## Limits

[README §5](README.md) lists the limits set before the run. These matter most to the outcome:

- **One run decides T1.** With s4 dropped and not replaced, time would have passed for Seikika (Holm p 0.048). The rules require a
  replacement, and nobody knows what it would show. Its agent read back a file that held only the output of its own command,
  which the rules allow, so the run stays.
- **Seikika's edits arrive fast only from local disk**, which is what this test uses. A portal that reads GitHub waits for its interval.
- This is the third test of one question on one catalog, and Seikika was changed after each. The designer wrote both guides and the change.
- Backstage's guide is still nearer to the answer. Its agents had to change only one path. Seikika also asks who may decide access.
- Nobody but the designer could check the token figures, or the model and effort as launched.
- Seikika was a development build, and its programs were supplied ready to run, as a release supplies them. Backstage's app is created and built.
- No web interface or browser sign-in was graded.

## Corrections to the frozen files

The README and harness stay as they were frozen. Two statements in them are wrong:

- README §7 says that one line of the designer's is removed from each host log. None had to be removed from the ten scored logs. Only practice run d3 had one.
- `hostlog.py` says that it can miss only very short commands. It missed one call of 20 to 70 seconds in each of b3, b4, b5 and s4. We have not found the
  cause. The container and app logs show no sign of work on the host in those calls, but cannot rule it out.

The independent claim-fit review added three points to the adjudication, which stays as its author wrote it. s4's agent also reported a `sleep 10` on the
host that no log shows, and waiting is not work. T1 would hold if s4 had taken 207 seconds or less, not 206. And on the tested build the entity address answers 404 with
a plain slash and 200 with `%2F`.

## For a later round

Record host commands another way. Test a catalog that fits neither guide, from a second repository.
