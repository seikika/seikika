---
id: D01M8VWHQNYQF2KWY07D1WS0X6V
decided: 2026-12-02T17:26:00Z
---

# Batch stale assessments; pin reviews to the judgment

## Decision Outcome

A feature change edits an assessment only when it falsifies a verdict: it removes or renames a
file a reason cites, or changes the behavior a reason describes. Other assessments it makes
stale stay stale until release preflight (`assess check --require-fresh`), which re-assesses or
refreshes them in one batch.

A review of an assessment (`assessment-quality`) is pinned to the assessment's judgment. The
fingerprint leaves out `subjectHash`, `rubricHash`, `at` and `contributors`, which
`seikika assess refresh` rewrites without changing a verdict. A refresh therefore no longer
makes the independent review stale.

During rapid development each pull request re-pinned every assessment whose subject it touched:
twelve for one connector change. Each re-pin also made that assessment's review stale, and that
review needs a different assessor. Parallel pull requests then conflicted on the same assessment
files and had to be re-synced after each merge. Measured on a branch that skipped every re-pin,
stale assessments regressed no ratcheted scorecard and `assess check` passed: CI only enforces
freshness at release preflight or with the `require-fresh-assessments` label. Re-pinning was a
habit taught by the `assess-entity` skill, not a gate.

A deleted citation still regresses the `meta-assessment` card, which is the signal that a
change has falsified a verdict. The 364 reviews that were current under the old fingerprint were
migrated to the new one in the same change; none changed state. See
[scorecards for scorecards](../design/scorecards-for-scorecards.md).
