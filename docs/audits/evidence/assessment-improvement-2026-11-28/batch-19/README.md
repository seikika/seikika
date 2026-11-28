# Meets campaign batch 19

The campaign retained **284 of 375 verified passes**. Fifteen original rule assessments were updated and now need independent review. Four evidence requests and one independent review served as controls in the 20-subject cohort. The full gate reports 87 handoffs and four evidence requests, with zero invalid files and zero unmatched subjects. [Frozen cohort](cohort.txt) · [Per-subject outcomes](outcomes.csv)

## Assessment and repair

The JSON Schema workspace connector now treats an absolute reference to the exact root schema ID as local. The regression checks direct and fragment references through both reference keywords, with external and near-match references still reported. The original assessment keeps the concern about relative references and nested schema resources.

The fifteen originals were reviewed against their implementations, fixtures, and cited design. First-attempt workflow failure evidence now includes links to the relevant attempts. The Agent Plugins workspace connector validates the actual plugin and MCP schemas, and recognizes client extension directories. The current recovery harness verifies restored ownership. The revised judgments record these observations separately from remaining limits in CI runtime, credential discovery, schema identity, and benchmark comparability. Original assessor attribution was preserved, and Codex was added as a contributor to each changed original.

| Evidence request | Evidence still needed |
| --- | --- |
| CLI skill coverage | Executed fixtures for allowed shared coverage and incidental mentions, plus checks for documented flags and exits |
| High-severity CI findings | The original pinned lint fixture and both finding summaries, or an independently reviewed revision based on a new dated reproduction |
| Fix names a place | A test of the checked-field substring alongside punctuation and dynamic evidence, and an actionable recommendation that addresses the observed behavior |
| Meta rubric | The original 19-assessment input snapshot for the published aggregate, or an independently reviewed revision based on a reproducible set |

## Retrospective

All 91 outstanding items now depend on independent review or specific evidence. For the 87 handoffs, a human dispatcher had to project assignment data out of a 115,747-byte queue and manually carry IDs, paths, participant exclusions, and current versions into a review packet. The queue limits display rows independently of the total. An export of a default-sized queue can therefore omit handoffs if the dispatcher overlooks that difference.

The handoff exporter now produces a 34,245-byte assignment CSV and the matching entity file. Each row includes both paths, both current hashes and the original participants. In this batch the export used one existing collector pass. Replay verified all 87 rows against the queue and independently read the original files for their participants. Every handoff listed Codex as an original assessor or contributor. A deliberately truncated queue was rejected before any rows were written. The packet prepares assignment, and the reviewer must still bring an independent identity and source-backed judgment. [Campaign procedure](../../../../design/scorecards-for-scorecards.md#work-through-a-campaign)

The clean-checkout ratchet discovered this retrospective as a new silver document after Git began tracking it. The first baseline update preceded that visibility. The final replay stages new evidence before regenerating the baseline, then checks the committed baseline with the CI mode.

## Replay

| Observation | Elapsed | Queue bytes |
| --- | ---: | ---: |
| Opening frozen cohort | 19.639 s | 190,408 |
| First verification after repairs | 19.159 s | 54,959 |
| Replay of the same cohort | 20.752 s | 54,959 |
| Full campaign gate with handoff output | 20.178 s | 115,747 |

The two verification queues were byte-identical. The release control was unchanged and returned neither kind of brief to Codex. The passing ID set matched batch 18 exactly. The full gate correctly failed with 91 below Meets. The strict ratchet passed with 122 skipped or non-gating unknown rule outcomes. Verification included 106 workspace connector tests, 12 assessment CLI integration tests, 173 portal assertions, Clippy, and Ruff. The first connector test run hit the sandbox's loopback restriction. The local emulator suite passed on rerun with loopback access. Live campaign verification skipped the runner and GitHub Actions connectors.
