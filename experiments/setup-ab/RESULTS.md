# Setup A/B: results (2026-12-25)

**Seikika did not win. Time was inconclusive, and Seikika lost on both other costs.** All ten agents,
five per product, set up a portal that passed every check. Seikika's agents used a median of 1.7
times the tokens and 2.3 times the tool calls.

| Hypothesis | Seikika 0.17.0, min / median / max | Backstage 1.58.0, min / median / max | Holm p | Wider range | Label |
|---|---|---|---|---|---|
| **S1, wall time (s)**, primary | 454 / 490 / 664 | 375 / 543 / 722 | 1.0 | 347 | Inconclusive |
| **S2, tokens** | 157,292 / 159,708 / 169,138 | 83,137 / 95,336 / 115,512 | 0.024 | 32,375 | **Fails**, Backstage lower |
| **S3, tool calls** | 25 / 27 / 31 | 8 / 12 / 14 | 0.024 | 6 | **Fails**, Backstage lower |

An agent that designed nothing here [applied the bar](ADJUDICATION.md) and dropped no run. Seikika's
lower median time is not a lead: it was faster in 12 of the 25 pairs, and its mean is higher.

The figures for each run are in [results/runs.tsv](results/runs.tsv). The designer copied time, tokens
and calls from the runtime's reports by hand. The [grades and command logs](results/runs) are beside
them.

## Why Seikika cost more

The agents' reports agree on the causes ([notes](results/friction.md)).

| Friction | Seikika runs | What we do |
|---|---|---|
| The Git files connector drops `Group` and `User` without a message, so each agent wrote its own reader and mappings. Every agent called this the largest cost | 5 of 5 | The connector's page now says so. Reading all seven kinds from files needs a product change: [#836](https://github.com/seikika/seikika/issues/836) |
| `connectors[].freshness`, which makes a running portal read again, was in no guide | 5 of 5 | [Fixed in the manifest guide](../../npm/site/src/content/docs/operators/manifest.md) |
| No small permission model to copy. Token mode does not start without one | 2 of 5 | The [migration guide](../../npm/site/src/content/docs/operators/migrate-from-backstage.md) holds one, with a test |
| A record ID without a prefix is rejected while `validate`, `doctor` and `/readyz` all pass, and `connector records` names neither the record nor the field | 3 of 5 | [#838](https://github.com/seikika/seikika/issues/838) |
| A kind whose first read failed is never read again until a restart | 1 of 5 | We reproduced it with the Backstage connector. Documented, and reported as [#837](https://github.com/seikika/seikika/issues/837) |

Backstage had friction too. Two of five agents unpacked the production bundle over the source tree,
which replaced `package.json` files, and rebuilt. A safety check of the agents' runtime refused one
script of the first Backstage run (b1), which may have cost it time. Three wrote a small module, because one broken file
under a wildcard location stops updates from the others. No agent set up sign-in to the
web interface, because Backstage refuses the guest provider in production mode.

## What ran

Every agent was a Claude Code subagent on the model `claude-opus-5-6`, started from one session with that
session's own settings. We did not record the reasoning effort. Claude Code on this machine was 2.1.358
when we looked after the runs. A [review after the run](../../.seikika/author-benchmark/assessments/benchmark-claim-fit/proposal/setup-ab.yaml)
failed the study's replay criterion for not naming these, and also corrected the count for the
permission model above from 3 to 2.

## Limits

[README §6](README.md) lists the limits set before the run. These matter most to the outcome:

- Five runs per arm find only large time differences.
- Time includes the waiting that agents chose to do while they tested updates.
- The catalog was in Backstage's own format. A team without such files was not tested.
- No web interface or browser sign-in was graded.
- `examples/acme-live` was removed from Seikika's source, because an earlier round had used it as
  help for one arm. Four of the five agents looked for it. One unscored trial that had it took 302
  seconds and 189,922 tokens.
- Every agent had this repository's `AGENTS.md` in its context, which favors Seikika.
- Runs s3, s5 and b5 ran a wait or a similar command outside the container and were kept. Without two or
  more of them, the losses on tokens and calls would be inconclusive.
- One catalog, one model, one machine. Everything above is about Seikika 0.17.0.

## For a later round

Close the connector gap first, because this round already measured it. Define "work outside the
container", log host commands, and let the harness record the usage figures.
