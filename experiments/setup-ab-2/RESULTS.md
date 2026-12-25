# Setup A/B, round 2: results (2026-12-25)

**Seikika lost on tool calls, and won nothing.** Time and tokens were inconclusive, and Seikika's median is the
worse one in both. All ten agents, five per product, set up a portal that passed every check.

| Hypothesis | Seikika at 7c65aa84, min / median / max | Backstage 1.58.0, min / median / max | Holm p | Wider range | Label |
|---|---|---|---|---|---|
| **R1, wall time (s)**, primary | 467 / 575 / 741 | 284 / 334 / 540 | 0.064 | 274 | Inconclusive |
| **R2, tokens** | 75,951 / 87,262 / 101,899 | 63,919 / 65,647 / 79,022 | 0.064 | 25,948 | Inconclusive |
| **R3, tool calls** | 12 / 14 / 18 | 6 / 6 / 6 | 0.024 | 6 | **Fails**, Backstage lower |

Inconclusive does not mean equal. Seikika's medians are 1.7 times Backstage's for time and 1.3 times for tokens.
An agent that designed nothing here [applied the bar](ADJUDICATION.md) and dropped no run.

[Round 1](../setup-ab/RESULTS.md) stays as published. Both products' documentation and Seikika itself changed
since, so this round shows no improvement or decline from it.

The figures for each run are in [results/runs.tsv](results/runs.tsv). The designer copied time, tokens and calls from the runtime's
reports by hand. The [grades and command logs](results/runs) are beside them.

## Where Seikika's agents spent more

From the agents' reports ([notes](results/friction.md)) and the command logs:

| Friction | Seikika runs | What we did after the round |
|---|---|---|
| Waiting for edits to arrive. The guide's `freshness` is two minutes, and the first add, edit and remove check took about six. Backstage's guide sets one minute, and three of its runs took about two | 5 of 5 | Nothing yet. It is a real cost of the setup as documented |
| The guide's `platform` group does not exist in this catalog, and the guide did not say what to do | 5 of 5 | The [guide](../../npm/site/src/content/docs/operators/catalog-files.md) shows how to name a person |
| `paths` lacks `org.yaml`, where this catalog's groups are | 5 of 5 | The guide names it |
| A person's ID is an email. The guide did not say so. Four agents had to explain differences in their own checks, and two wrote an ID that matches nobody | 5 of 5 | The guide says so, and that `validate` does not check it |
| A token of someone who is not an administrator gets some fields redacted | 3 of 5 | The guide says which, and how to check with `/v1/me` |
| Changing the policy of a running portal needs the digest it replaces, and a restart | 3 of 5 | The changes above address the reasons these agents had. The step stays |

We tested the guide's new lines on a portal over the example's three repositories. No agent has measured
their effect.

Backstage's agents followed their guide without a failed step. All five also took its optional
module, which the task does not need, so its cost here is probably overstated. No agent in
either arm set up browser sign-in, and the task did not ask for it.

## Limits

[README §5](README.md) lists the limits set before the run. These matter most to the outcome:

- **The guides fit the task unequally, and favor Backstage.** We wrote both. Backstage's names the port, `org.yaml` and the database user of this machine.
- Five runs per arm find only large differences. R1 and R2 are both close to the line. Without b3, tokens would be a loss for Seikika.
- Nobody but the designer could check the token figures. The adjudicator bounded the seconds and confirmed the calls from the logs.
- Seikika was a development build, and s3 used the mapping package from the source tree in place of the one at `v0.17.0`.
- Every agent had this repository's `AGENTS.md` in its context, which favors Seikika.
- One catalog in Backstage's own format, one model, one machine. No web interface or browser sign-in was graded.

## For a later round

Let the harness write the usage figures. Test a catalog that fits neither guide, with a second repository.
