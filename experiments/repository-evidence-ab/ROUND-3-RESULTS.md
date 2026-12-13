# Round 3 results

**The registered round and the replacement-block comparison were inconclusive.**
The original had three provider HTTP 404 failures. The replacement comparison
had three gradeable reports per arm. Seikika's median was 12/20 and direct
inspection's was 13/20. Seikika also had more material unsupported claims than
each rival. The registered two-point margin was unmet in either direction.

| Arm | Original scores by block | Original median | Replacement comparison scores by block | Replacement median | Replacement unsupported claims |
| --- | --- | ---: | --- | ---: | ---: |
| Seikika | 12, 14, 11 | 12 | 12, 13, 11 | 12 | 12 |
| OpenClauseSpec | 3, provider error, 10 | 6.5 | 3, 6, 6 | 6 | 9 |
| RepoWise | 10, 10, provider error | 10 | 10, 11, 10 | 10 | 10 |
| Direct inspection | 12, 10, provider error | 11 | 12, 13, 13 | 13 | 10 |

The comparison retains the entire original first block and uses both complete
replacement blocks. One OpenClauseSpec report in the retained block was
truncated and gradeable. The original medians use gradeable sessions only.
Original unsupported claim counts were 10, 4, 6, and 7 in the table's arm order.

## What changed in the workflow

All three Seikika sessions in the replacement comparison got a usable combined
overview on shell call 2 or 3 and made zero raw `resolve --records` calls.
All four arms still had a median of 17 shell calls. Median elapsed seconds were
81 for Seikika, 91 for OpenClauseSpec, 229 for RepoWise, and 127 for direct
inspection. Median total tokens were 102,182, 86,104, 174,317, and 100,857,
respectively. Timing and usage are descriptive for these runs.

The final Seikika reports still promoted some tool matches into configuration
claims, including Clippy and OSV-Scanner in ripgrep. They also lost scope when
transcribing totals. The checkouts contain 426 tracked entries, including
ripgrep's `HomebrewFormula` symlink. The overview reports 425 regular files.
The report needs the counting rule along with the number. The benchmark scores
retain the arbiter's original judgments.

## Adjudication and limits

A fresh independent arbiter checked the 20 anonymous submissions against the
pinned checkouts and the same rubric. The three empty originals were scored
zero and were excluded from arm medians by the participant infrastructure
rule. The arbiter's attempts to reproduce runtime claims were limited by
missing Cargo, pytest, and XO in its checking environment. It distinguished
false source claims from unsupported execution claims. Both judgment sets were
validated and sealed before disclosing either allocation. Automated attempts
are archived alongside the independent scorecards. The redundant automated
replacement grading was stopped after the independent judgments were sealed.

The fresh calibration scored the positive, target-miss, and invalid-success
controls at 18, 1, and 13. All registered control decisions matched. The
historical Round 2 Seikika median was 5/20. The study had no concurrent prior
Seikika arm, and three reports per arm support a descriptive comparison on
these repositories.

[Round 3 registration](ROUND-3.md) · [Provider recovery](ROUND-3-RECOVERY.md) ·
[Independent adjudication](ROUND-3-ADJUDICATION.md)
