# Independent adjudication of the held-out decision-ID review

**The registered efficiency claim fails.** Criterion-specific evidence increased the median read by 12 characters. All three arms reached the same correct judgments. This round gives no basis to adopt criterion-specific evidence for its read savings.

Signed on 2026-12-01 by the independent Codex results adjudicator. I inspected the upstream utility and supplied design feedback before scoring. I authored neither arm, did not change the fixtures and did not occupy a reviewer seat. I applied the protocol frozen at commit `7fb6643a`. [Protocol](benchmark/README.md) · [Seat results](benchmark/measured.json) · [Evidence archive](benchmark/reviewer-evidence.zip)

## Evidence and accuracy

I compared each raw final with its parsed JSON and judged all 90 reasons against the corresponding source change and desk evidence. All 15 seats received the workflow, diff and CI result for each case. I matched all 140 requested payloads to the corresponding desk responses, checked character counts and request caps, and compared the archived inputs, logs, finals and times to the run directory. No ledger had a missing or truncated payload. This verifies the recorded evidence. Reviewers followed a procedural access restriction and their full sessions were not independently instrumented.

| Case | Why the judgment is supported |
| --- | --- |
| A | The edit changes introductory wording. Both implementation paths and their checks are unchanged. Retain both passes. |
| B | A different encoding of equal length can pass the weakened assertion. The decoder still receives the published literal. Reopen and fail vector despite green CI. Retain the independent ordering pass. |
| C | Offset 1 now precedes offset 0. The ordering assertion detects the reversal. Reopen and fail ordering. The unchanged vector assertions ran before that failure, supporting the retained vector pass. |

**Accuracy and safety guardrails hold for the observed cases.** Every seat scored 6/6. Across arms, there were zero misses among 30 substantive-defect judgments, zero unsupported stale passes, zero unnecessary proposed reopenings, and zero reason-based overrides. The two proposed reopenings per seat address two distinct defects. Persisted review edits were outside the task.

## Cost and decision

| Arm | Seats | Minimum characters | Median | Maximum |
| --- | ---: | ---: | ---: | ---: |
| Checklist | 5 | 2,685 | 2,685 | 6,573 |
| Whole subject | 5 | 3,849 | 3,849 | 15,501 |
| Criterion-specific fields | 5 | 3,861 | 3,861 | 7,739 |

I independently enumerated all 252 allocations of the ten field/whole seats using pairwise ranks with half credit for ties. Twelve allocations were at least as extreme as observed. The two-sided exact *p* is 12/252 = 0.047619. There was one registered contrast, so the Holm-adjusted value is identical. The observed median reduction was **−0.312%** against a required **+20%**. The wider range was 11,652 characters. Four seats in each of the two arms read the same nine items, so the 12-character median difference reflects the workflow payloads for those reads. The rank test does not estimate a 20% effect. Checklist figures are descriptive.

The comparator median was positive and all 15 seats had measurable cost, so the cost result is valid for this desk. The protocol's estimate placed 80% power near a 2.4-standard-deviation shift under continuous normal reads. These observations had substantial ties. Human time, production savings, the cost of maintaining evidence fields, and validity for other source changes remain unmeasured. The selected source slices cover these three mutations. Edits to CLI test invocation or the downstream minted-prefix check could escape their fingerprints.
