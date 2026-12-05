---
name: assess-entity
description: Assess a Seikika entity (a rule, scorecard, crate, workflow or anything a portal has a rubric for) against the portal's rubric, and record the judgement as an assessment file or in the portal's database. Use when asked to review, judge or assess standards, scorecards, rules or components, or when a review-* scorecard says an entity is unassessed or stale.
metadata:
  status: pre-release
---

# Assess an entity

Seikika calls no model. You are the assessor: the portal gives you a rubric and the facts, you judge,
and the portal stores your judgement as data that scorecards read.

1. **Get the brief.** Run `seikika assess brief <entity-id> --portal <dir>` (add `--fixtures` for a
   portal you can't run connectors for), or call the `assessment_brief` MCP tool on a running portal.
   The brief lists the rubric's criteria, the entity's facts, its `subjectHash`, the file to write and
   a template.
2. **Read the sources the facts point to,** not just the facts: the manifest entry, the code, the design
   doc a scorecard cites. A criterion is a question a deterministic check can't answer, so the answer
   is in what you read.
3. **Judge each criterion** `pass`, `fail` or `unsure`:
   - `reason`: one or two sentences that cite what you read (a file, a decision, a number).
   - `quotes`: the text the verdict rests on, copied verbatim with its repository `path` and `line`
     (`{path: docs/plan.md, line: 40, text: "..."}`). `seikika assess check` finds each quote in the
     file it names, so copy, don't paraphrase. Required when the rubric sets `requireQuotes`.
   - `suggestion`: for `fail` and `unsure`, the change that would make it pass.
   - `since`: keep it where the template sets it, on a criterion the replaced assessment left
     open that still fails or is unsure; remove it where the criterion now passes. Each `fail`
     or `unsure` verdict is a finding (`seikika assess findings`), and only a pass closes it.
   - Say `unsure` rather than guess. An `unsure` with a good reason is more useful than a wrong
     `pass`.
4. **Write the assessment** to the path the brief names (under the portal's `assessments/`), keeping
   `subjectHash` exactly as given. Put your harness in `assessor.name`, and your `model`, harness
   `version` and `config` (skill or prompt version) when you know them, the same way every time:
   together they are the assessor id a rubric's calibration qualifies (`assess-calibrate`). Put
   today's date in `at`.
5. **Check it:** `seikika assess check <dir>` validates every file against
   `crates/seikika-model/schema/assessment.schema.json` and the rubric, and lists entities as fresh, stale or missing.
6. **Portals without a repository:** push instead of committing, with
   `seikika assess submit <file> --portal <dir> --url <server>` and the connector token in
   `SEIKIKA_CONNECTOR_TOKEN`.

For example, from a Seikika source checkout, brief a scorecard in its own portal,
using its CI connector skips:

```sh
seikika assess brief scorecard:seikika/maintainer-crate --portal .seikika --skip runner,github-actions
```

## Rules

- Assess the version you were briefed on. If the entity changes, the assessment goes stale; brief and
  assess again rather than editing `subjectHash` by hand. When you re-read the sources and every
  verdict still holds, `seikika assess refresh <id> --by <name>` re-pins it and records you.
- When you change an assessed entity, edit its assessment in the same change only if the change
  falsifies a verdict: it removes or renames a file a reason cites, or changes the behavior a reason
  describes. Otherwise leave the assessment stale. Pull-request CI reports staleness without
  failing, and release preflight (`assess check --require-fresh`) re-assesses stale entities in one
  batch. Re-pinning in every change spends a review on each edit and makes parallel changes conflict
  on the same files.
- Never write an assessment you didn't make. If a criterion needs access you don't have, say `unsure`
  and name what you couldn't read.
- If you add or materially change verdicts while preserving the original assessor's verdicts,
  record your name in `contributors`. Use a reviewer who did not author any of the verdicts.
- Assessments are advisory: `review-*` scorecards report them but never gate a merge. Don't weaken a
  verdict to raise a level, and never flip one to close a finding without re-reading the subject:
  `seikika assess findings --changed-since` refuses a verdict changed under the same `at` and `subjectHash`.
