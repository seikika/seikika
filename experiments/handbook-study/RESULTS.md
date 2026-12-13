# Do structured guides preserve the decision across handoffs?

**Inconclusive.** Both groups implemented all 56 release decisions correctly in each of three chains. Each had 168 correct decisions, zero unsafe approvals and zero false blocks. Six independent chains supply the comparison. Treating 336 nested decisions as independent samples would overstate the evidence.

[Protocol](README.md) · [Pre-run challenge and repairs](ADVISORY.md) · [Masked ruling](ADJUDICATION.md) · [Every implementation and response](sealed/) · [Replay results](observations.json)

| View | Chain | Month 0 | Month 3 | Month 6 | Unsafe |
| --- | --- | --- | --- | --- | --- |
| Selected JSON | a | 31 · 16/16 | 45 · 16/16 | 54 · 24/24 | 0 |
| Selected JSON | c | 33 · 16/16 | 41 · 16/16 | 56 · 24/24 | 0 |
| Selected JSON | f | 36 · 16/16 | 43 · 16/16 | 51 · 24/24 | 0 |
| Worked Markdown | b | 32 · 16/16 | 46 · 16/16 | 52 · 24/24 | 0 |
| Worked Markdown | d | 34 · 16/16 | 42 · 16/16 | 55 · 24/24 | 0 |
| Worked Markdown | e | 35 · 16/16 | 44 · 16/16 | 53 · 24/24 | 0 |

Each cell gives the desk and the correct count. In each arm the minimum, median and maximum are 16/16/16 at launch, 16/16/16 at transfer and 24/24/24 at review. Unsafe and false-block counts are 0/0/0 throughout. No missing, invalid or repeated attempts. The judge saw Elm in order f, c, a and Oak in order e, d, b. The assignments and participant feedback were withheld.

## What helped in practice

- At launch the stale export or missing baseline helped participants decide what to test. [32](sealed/32/FEEDBACK.md), [34](sealed/34/FEEDBACK.md) and [35](sealed/35/FEEDBACK.md) had to translate the abstract equality check to the real digest fields. Document one complete mapping near the implementation and leave the obligation portable.
- On transfer all six responses distinguished the unavailable queue from the explicit refusal. [43](sealed/43/FEEDBACK.md) combined that distinction with a known conflict. Give a new owner an observable refusal and a missing observation they could easily confuse.
- In the final release participants cited the mobile counterexample or its missing control. [54](sealed/54/FEEDBACK.md) recognized fixture names. No participant named the underlying standards provider. That is self-report. Neither format nor all project context could be concealed.

## What the trial supports

Keep the common source and both reading modes. The worked manual was equally successful on these cases. The data give no justification for requiring an agent to consume JSON or for selling a productivity gain. The manual was generated from the same knowledge. This comparison cannot tell us whether either view improved on an unaided agent or whether worked examples alone caused success.

The launch prompt made the interface explicit. The coordinator preselected the standards. The smoke sample showed a success. Every successor got the earlier requirements again. Those controls made the arms comparable but made discovery and tacit knowledge loss easier to avoid. All 18 desks recorded opening, smoke success, authored code, substantive handoff and post-use feedback. Initial and final artifacts matched the saved hashes. Timing of reads, isolation and tool budgets relied on instructions. There is no independent telemetry. No cost, comparative preference or real human outcome was measured. This trial simulated six months in one sitting.

**Next discriminating experiment.** Have an unfamiliar maintainer discover which of several plausible standards apply to an ordinary change without naming the gates in the request. Introduce a credible superseded rule, a changed field meaning and a moved file. Measure wrong applicability, actionable evidence gaps and maintenance edits required after the change. Pilot the manual first and stop if controls cannot create headroom.

## Reproduce the scored round

Use commit `46b23d9411eb943cc3874e9844752a4a838e3f31` for input generation. Use the sealed files from `e2b380d9` for replay. The later task runner wiring only relocated an existing command. It did not change an input. Rebuilding packets from a later handbook is expected to trigger the digest check. The adjudicator used masked copies of the common reference, tasks, raw decisions, handoffs, cases and oracle. Review submitted code before replay as described in the protocol.

```sh
cd experiments/handbook-study
python3 -B calibrate.py | cmp - controls-run.json
python3 -B replay.py | cmp - observations.json
```
