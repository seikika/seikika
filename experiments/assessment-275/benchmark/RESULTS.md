# Held-out review results

Fifteen fresh review agents completed the frozen three-arm desk exercise. Every agent requested the workflow, patch and CI result for each case. Some also requested complete source. All 15 identified the weak assertion in B despite green CI and the reversed ordering in C. Each retained the two applicable earlier judgments in A. The frozen scorer recorded 90 correct criterion decisions across 15 independent observations. The independent adjudicator evaluates the reasons and assigns the final labels separately.

| Workflow | Reviewers | Correct decisions | Minimum characters read | Median | Maximum |
| --- | ---: | ---: | ---: | ---: | ---: |
| Checklist plus Git and CI | 5 | 30/30 | 2,685 | 2,685 | 6,573 |
| Whole-subject evidence | 5 | 30/30 | 3,849 | 3,849 | 15,501 |
| Criterion-specific evidence | 5 | 30/30 | 3,861 | 3,861 | 7,739 |

Criterion-specific mapping identified four judgments to carry forward and two to revisit. Its median read was 12 characters higher than whole-subject review (0.312% higher). The preregistered target was 20% lower. The two-sided exact rank-permutation p-value is 0.047619 (12/252, one registered contrast); the result does not establish a reduction. W was 11,652 characters. The checklist comparison is descriptive. Output text lengths and the choice to request full source account for the separation and wide ranges. Given three small changes on a single utility with visible patch context, generalization to larger repositories or live maintenance would require additional data.

The underlying source was pinned to PR #282 commit ada6aa35. The public preregistration commit was 7fb6643ab93af3b36ee04869b9123801cd02b546, with frozen tree 817ca0b745a8016d6a84d78c59356466c7172759. Each managed agent started without inherited context and used the same model and settings without overrides. An initial local Codex CLI transport probe failed before receiving a task. No scored seats were replaced. Measurements cover evidence payloads surfaced through the bounded desk. Agent-side end-to-end token usage, exact model build, active author and reviewer minutes, tool wait and actual CI queue wait were unavailable. The archive includes timestamped responses, first-to-last request spans and launch-to-capture upper bounds. Prepared workflows used identical CI output. No observed reviewer reported an access or truncation fault.

[Download the complete reviewer evidence](reviewer-evidence.zip) for the commands, payloads, 15 final messages, allocation, timing and source packets. ZIP SHA-256 is `0975ecd785d263294892a2f781d2d706819d8fec29ced9115796d815450a7a1c`. Reproduce the frozen mechanical score from this directory:

```sh
out=$(mktemp -d)
unzip -q reviewer-evidence.zip -d "$out"
(cd "$out" && sha256sum --check SHA256SUMS)
python3 adjudicate.py "$out" | diff - measured.json
```
