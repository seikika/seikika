---
id: D01M92BWVJ8GY2QDM4CWQ0H5RMR
decided: 2026-12-05T14:00:00Z
---

# Findings have stable ids and owners, and close only by a fresh pass

## Context and Problem Statement

This adopts the finding lifecycle of the [clean-room assessment design](../clean-room-assessments.md).
It builds on [criteria carry revisions](./D01M92BWVFY8EDK7BBMXPY80K1G.md), on
[waivers that end](./D01M8Z2FXGPT86NTKBEAVKGYMW1.md) and on
[judgement is pushed](./D01M7WHQA9G0000000000000000.md) (D79). The design is
[assessment-trust.md](../design/assessment-trust.md) §5.

**Problem.** A fail verdict was a line in an assessment file. Nothing named it apart from the file,
nothing said who should act on it, and editing the verdict to `pass` closed it as surely as fixing
the subject did. Campaigns could count subjects with open findings, not the findings themselves.

## Decision Outcome

**Decision.**

| Question | Answer |
|---|---|
| What is a finding? | One fail or unsure verdict of the latest assessment of a subject against a rubric, or one part it names (`parts`) |
| What is its id? | `finding:<rubric>/<subject>#<criterion>`, with `/<part>`. The criterion is named by its identity, the first name it had, so rewording, renaming with `replaces` and re-assessing keep the id |
| Where do findings come from? | The core's `seikika-assessments` connector sends a `finding` record for each, beside its `assessment` records. `finding` has no reserved kind (D01M91JBXQ58ZQ5ECCKPE4DJB9W): meta-scoring catalogs it as `Finding` |
| Who owns one? | Its subject's owner. `seikika assess findings` resolves it as an entity page does |
| How old is one? | A verdict may carry `since`, the day the finding was first raised. `assess brief` writes it into the template for each criterion the replaced assessment left open, so it survives re-assessments that still fail. It must not be later than `at`, nor sit on a pass |
| What states does one have? | `open`; `stale` when its subject changed since, perhaps fixed; `due` when the rubric revised or added its criterion; `orphaned` when its subject is gone |
| How does one close? | By a later assessment that passes the criterion (`passed`), or because its criterion or subject is gone (`retired`, `subject-removed`). A verdict flipped under the same `at` and `subjectHash` (`edited`) or an assessment deleted while its subject remains (`deleted`) closes nothing honestly: `seikika assess findings --changed-since` exits 1 on either, and the PR route `assessment-findings` runs it and asks whether each pass re-read the subject |
| How is one accepted? | With a waiver on meta-scoring's `meta-finding` scorecard, entity the finding id. Waivers already require a decision and an `expires` day and lapse when one passes, so a finding is never accepted for good |
| How are findings scored? | `meta-finding`: `current-question` at bronze (the criterion isn't due) and `shows-evidence` at silver (the verdict quotes what it rests on). Advisory to the ratchet: findings come and go with judgement, and a revision that makes one due is not an error |
| Campaigns | `close-review-findings` keeps measuring scorecards whose review passes. A closed finding leaves the catalog, so a campaign over findings would count only the open ones and could not show progress |
