---
id: D01M8XJEK8YFTC5R51AKQA6P33X
decided: 2026-12-03T12:00:00Z
---

# A rubric for rubrics, not for assessments; meta-standards for tracks, campaigns and cost

## Decision Outcome

**The default meta-standards no longer review assessments. `assessment-quality` and
`review-assessment` are removed from `packages/meta-scoring`. A rubric for rubrics,
`rubric-quality`, judges every rubric once, itself included, and `review-rubric` reports it.
Assessments keep their deterministic form check (`meta-assessment`). Review gold (`review-rule`,
`review-scorecard`, `review-crate`) no longer needs a second agent's review: it needs a current
assessment, complete on the current rubric, with no failing criterion and every reason cited.**

## Decision Drivers

1. **Why: grain.** Judging each assessment is the same mistake as judging each field of a kind. The
   rubric decides what every assessment under it asks, so judging the rubric covers its assessments
   once. Measured on this repository before the change:
   - 385 `assessment-quality` reviews sat on top of 414 assessments, nearly doubling the judgement
     spent on every subject;
   - a full refresh of `assessment-quality` cost 1,540 verdicts, more than `rule-quality`'s 1,168,
     the rubric it mostly reviewed.
2. **Why: the recursion stops after one step.** An assessment of a rubric is keyed to the rubric's
   definition hash. Writing it changes no definition, so it makes no other assessment due.
   `rubric-quality` assessing itself is the fixed point. Editing `rubric-quality` stales one
   assessment per rubric: eight here.
3. **Independence** was the reason for reviewing assessments (D01M831P5QWJQ4A2FT85N5MXJQF): one of
   three early reviews was a self-review. It is now carried by the deterministic checks on each
   assessment (a named assessor, citations that resolve) and by judging the rubric that guides every
   assessor. An operator who still wants assessment reviews can declare a rubric on `Assessment`:
   the assessment queue still routes one named `assessment-quality`.
4. **Also decided: cost is a meta-standard.** `meta-rubric` gains:
   - `one-question`: each criterion is one question;
   - `short`: at most `criteriaBudget` criteria (default 6);
   - `within-budget`: a full refresh costs at most `verdictBudget` verdicts (default 400), measured
     as committed assessments × criteria.

   `rule-quality` exceeds it at 1,168 and is recorded as a finding.
5. **Also decided: tracks, campaigns and budgets.** `describe portal` emits `track` and `campaign`
   records:
   - `meta-track`: described, holds a scorecard, links its goal, at most `openCampaigns` open;
   - `meta-campaign`: in a track, described, dated, bounded by `campaignMaxDays`, with a milestone
     when long;
   - `health-campaign`: advisory, because it reads the date; flags a campaign left open past its
     end;
   - `meta-scorecard` adds `in-track`, `concise-title` and `short-levels`;
   - `meta-kind` adds `fields-within-budget`.

   Every number is chosen, labelled, and a package parameter.

6. **Reconciled with D01M8XH5HSWCWZE1TZ53R3AHZA9**, which added a `rubric-quality` of its own in
   parallel. There is one rubric, with six criteria (`criteriaBudget`). Three of that decision's
   criteria, `one-question`, `draws-the-line` and `examples-calibrate`, each have a deterministic
   form check on `meta-rubric`. What only judgement adds to them, whether two assessors would
   agree, is `answerable`. Its `not-redundant` merges into `needs-judgement`, which now also
   covers overlap between criteria and scanners in standard slots. `covers-the-risks` and
   `fails-when-it-should` are kept as they were, and `right-grain` and `stable-subject` come from
   this decision. `review-rubric`'s gold needs no independent review. Its campaign,
   `sharpen-rubrics`, is kept.

## More Information

**Status:** ✅ amends D80 and D01M831P5QWJQ4A2FT85N5MXJQF (assessment reviews), D71 (the meta
standard's scope) and D01M8XH5HSWCWZE1TZ53R3AHZA9 (the criteria and gold of `review-rubric`)

**Where:** [docs/design/meta-standards.md](../design/meta-standards.md),
`packages/meta-scoring/fragments/{assessments,catalog,programs}.yaml`, `crates/seikika-cli/src/{meta,model}.rs`,
`.seikika/campaigns.yaml` (`sharpen-rubrics` replaces `review-assessment-evidence`)
