# Design Audits: Independent, Rubric-Scored Reviews of Rendered UI

*Status: decided 2026-11-24 (D01M85MK7FCRXH2TRMRKXTNA5GT); evidence, probes, panel and stop rule
revised the same day (D01M87PSM9YQGGW3YQ5X4XCJP63) after a 36-round loop measured one auditor's
noise ([design-loop-efficiency-2026-11-24.md](../audits/design-loop-efficiency-2026-11-24.md)).
The agent skill is [`design-audit`](../../plugins/seikika-operator/skills/design-audit/SKILL.md);
the records are in [docs/audits/](../audits/).*

**About:** the box. It is how the maintainer SDLC's `design-review` stage judges what the box
shows readers: the hosted report, the minimal UI and any custom view. It wraps no tool. Playwright and axe-core are used
as they ship.

---

## 1. Conclusion

The [UX handbook](../../verification/product/design/README.md) connects this procedure and its original rating anchors to the browser checks, worked cases and executable [panel comparison](../../standards/design-panel.yaml). The four joy dimensions measure delight. Preserve each of them separately from usability. The first measurement establishes a baseline and cannot establish a change in medians.

A UI change is judged in two tiers. **Probes** check what a machine can: every Storybook story,
over fixtures from at least two reference portals, at 1280 and 390 px in light and dark, with no
script error, no serious axe-core violation (WCAG 2.2 A and AA, so 24 px targets) and no sideways
scroll. They run in CI in under a minute. **A panel of three independent auditors**, who see only
rendered evidence, judges the rest against a fixed rubric and named reader tasks. The person or
agent who made the change fixes but never scores.

Before drawing a screen, name a reader, a benefit they could notice, a
task that could disprove it and the usability risk. Reserve a task for trying
the interaction, undoing it and explaining the feedback. Freeze the benefit
and task with the brief. Keep a trace per reviewer. Ask what happened before
asking for a preference. A screenshot-only panel leaves interaction quality
unknown. [Record the three decisions](../../verification/product/design/README.md#three-decisions)
separately, even when the comparison passes.

A regression comparison passes when:

- the probes pass;
- no severity-3 or 4 finding is open;
- on every dimension the round targeted, the panel's median did not fall.

The comparison loop stops when two passing rounds in a row raise no targeted median, or when every targeted
dimension is at 4. A median over three auditors is the verdict, not any one score. In the report's
second loop, which used one auditor per round and required that no dimension fall, a dimension
fell in 14% of round-to-round comparisons and rose in 14% over 22 plateau rounds. A round with no
fall then had a 22% chance, so that rule rarely passed and the loop ran 36 rounds
([design-loop-efficiency-2026-11-24.md](../audits/design-loop-efficiency-2026-11-24.md)).

When a median falls, the cited evidence says why: on a view the change touched it is a
regression, and on a view it did not it is a finding earlier panels missed. Both are fixed in the
next round.

| Step | Who | Output |
|---|---|---|
| Name readers and tasks | Implementer, before looking | 3–6 tasks with what counts as an answer, at least one on the second reference portal |
| Probe | `npm run probe` in `report-ui` (CI) | Pass or the failing story, view and rule |
| Capture | Script, from a Storybook build or a served page | Screenshots (desktop and mobile, light and dark) and `metrics.json` |
| Audit | Three fresh auditors, blind, independently | Task outcomes, U1–U10 and J1–J4 scores, ranked findings, joy ideas; the record keeps each and the median |
| Prioritise and fix | Implementer | Severity 3–4 findings first, then joy that reinforces a task; each fix says whether it is the box's or a portal's |
| Re-audit | A new panel each round, blind to earlier scores | Another median table, until the stop rule holds |
| Publish | Implementer | `docs/audits/<surface>-<date>.md` |

### Start from a decision the reader owns

Write one row per job before choosing a chart. Capture the reader, the event that
brought them here, the decision, what they already know, the costly wrong answer,
the minimum evidence, the next action and what must survive interruption.
A platform lead can be a first-time visitor in one portal and an expert in another.

For a shared report, reserve tasks for learning the software, tracing check
evidence, requesting an action and reviewing the standard itself. Pair a
saved report with a request-capable sandbox. Collect separate outcomes for
each job, including whether a newcomer can explain a relationship in their
own words. A short time to find a score says little about these other tasks.
Use screenshots for recognition and real interactions for completion. Report
simulated walkthroughs separately from observed use by people.

| Reader and trigger | Decision and misleading shortcut | Smallest useful interaction | Evidence of benefit |
|---|---|---|---|
| Executive opening a meeting | Where should we invest? A high pass rate can hide missing checks. | One number beside its denominator, evidence gaps and a printable handoff | The page still makes sense away from the app. |
| Platform lead assigning work | Which queue is largest? A level count can reverse the ranking. | Sort a count matrix by the outcome they own | Name the right queue and distinguish volume from rate. |
| Maintainer interrupted by a review | Which item can I repair? A rule title may hide unrelated findings. | Follow a branch to evidence and go Back | Recover the same rule, population and page without retyping. |
| New contributor | What lives here? The largest kind can hide small libraries. | Switch directly to searchable inventory | Reach a named member in a second portal. |
| Standards owner | Did the criteria hold? A polished standard can still fail in practice. | Separate meta-health, adoption and observed outcomes | Explain whose work the result describes. |
| Operator recovering a request | Can I safely retry? Missing acknowledgement can look like failure. | Keep request identity and the last known state in view | Recover the existing run without a duplicate. |

For each row sketch two plausible ways to answer. Try the simplest useful default,
then a view that exposes a relationship or a tradeoff. Counts suit queues, a matrix
suits comparisons, a tree suits paths to evidence and a graph suits dependencies
with multiple parents. Keep a text route and a way back. Reject a view when it adds
steps without changing what the reader can learn or hand off.

Follow the decision through to the underlying evidence. For a linked count,
compare member identities and qualifications across the landing view, alternate
views, a copied link and reload. Include two different groups of the same size.
For a suggested repair, sample each distinct class of finding the rule can emit,
including the extremes. Check whether following the advice would address the
observed problem. Record a mismatch against the source of the advice so every
surface benefits from the correction.

Audit breadth by listing entry points, empty and restricted states, exports and
recovery paths alongside stories. Distinguish a link inventory, a rendering check,
a task replay and a reader judgement. Then audit depth by spending independent
reviews on consequential mistakes and repeated detours. In the next lap, try a
counterexample such as a missing measurement, a waiver, a filtered return or an
unfamiliar second portal. Keep simulation results separate from observed adoption.
See the [worked audit](../audits/reader-journeys-2026-12-13.md).

## 2. Why this process, and not a checklist

The hosted report had a design skill (`report-ux`) with reader jobs and reject criteria. The
maintainers who built the page applied it, and the page still read as "functional but joyless,
hard to understand, homogeneous". A checklist written by the builders checks the builders'
intent. Three things were missing:

| Gap | Remedy | Basis |
|---|---|---|
| The builder judged their own page | A separate auditor who never sees the source, the diff or earlier scores | Evaluator effect in heuristic evaluation (Hertzum and Jacobsen); anchoring |
| Nothing measured delight | Four joy dimensions alongside ten usability dimensions | Norman's three levels of emotional design; Walter's hierarchy of user needs; Kano delighters |
| "Better" was a feeling | Scores 0–4 with cited evidence, task outcomes, and metrics such as axe-core nodes and monospace share | Nielsen's heuristics and severity ratings; WCAG 2.2; cognitive walkthrough |

## 3. The rubric

The rubric is in the skill's
[references/rubric.md](../../plugins/seikika-operator/skills/design-audit/references/rubric.md). Its
dimensions:

| Usability | Joy |
|---|---|
| U1 Answer first · U2 Reader's language · U3 Recognition over recall · U4 Hierarchy and scent · U5 Data integrity · U6 Consistency · U7 Wayfinding and control · U8 Honest states · U9 Accessibility · U10 Density and responsiveness | J1 Visceral · J2 Behavioral · J3 Reflective (progress and pride) · J4 Voice |

Joy never outranks usability: a delighter that hides data, slows a task or fails contrast counts
as a regression. Visual-variety metrics, such as distinct font sizes, hues and SVG count, describe
a page. They are not targets.

## 4. Relation to `report-ux`

`report-ux` stays the design brief for the hosted report: reader jobs, modes, patterns adopted.
`design-audit` is how a change to that page, or any other rendered surface, is judged. A report
change follows `report-ux` and then a `design-audit` pass.

## Lessons from the 2026-11-30 refinement loops

The [research log](../research-log/2026-11-29-assessment-evidence-hierarchy.md) records six focused iterations. They used internal inspection and simulated Storybook interactions; they were not the independent panel described above and did not include representative readers. These observations suggest useful things for future task reviews to look for:

- **Follow a task through transitions.** Include the state before an action, the result, and recovery. An isolated error frame did not reveal that an old run could remain visible after a later, unconfirmed dispatch.
- **Name what is known and what is missing.** Separate a failed or restricted read from an empty result; distinguish a snapshot mismatch from a connection failure. Keep available sibling data visible and offer a recovery that actually applies to that condition.
- **Keep evidence and guidance distinct.** Assessment citations and links from recorded explanations answer a different question from rubric documentation. A missing reference should be visible rather than silently omitted.
- **Treat uncertain writes carefully.** If a submission may have succeeded without returning a run ID, do not associate an earlier run with it or imply that the new run can be checked in the UI. Explain the uncertainty and a realistic next step before retrying.
- **Make the review surface navigable as it grows.** A journey index and interactive stories help reviewers reach and exercise relevant scenarios; a built-link check cannot tell whether people can find or understand them.
- **Keep the evidence boundary explicit.** Record which scenarios and widths were checked, whether behavior was simulated, and whether keyboard, screen-reader, live identity-provider and real-reader reviews actually occurred. A passing probe or a stale assessment is not a usability verdict. A changed review input can make an earlier assessment stale; check its status rather than carrying its conclusion forward.

A PR preview can also be cancelled after merge. Inspect the provider's outcome and the subsequent main-branch build before interpreting a failed preview check; timing alone does not prove why it was cancelled. The entity-detail PR's cancelled preview was followed by a successful main build.

## 5. Limits

- An agent auditor stands in for readers; it does not replace them. Before a release that
  defines a surface, add five real readers on the same tasks, following Nielsen's five-user rule.
- Auditors have variance, which is why the verdict is a panel's median. Even so, treat a
  one-point move on one dimension as noise. A move across many dimensions, or a task going from
  partial to success, is signal.
- Probes catch only what they measure. Contrast inside images, motion, wording and whether a
  task can be done stay with the panel.
- Two reference portals are better than one, but both are repository portals. A central portal
  with many teams is a third reference, not yet built.
- The rubric scores the page as served. Performance on large portals is out of scope.

## Sources

- J. Nielsen, *10 Usability Heuristics for User Interface Design* (1994, updated 2020) and
  *Severity Ratings for Usability Problems*, Nielsen Norman Group.
- J. Nielsen, *Why You Only Need to Test with 5 Users* (2000), Nielsen Norman Group.
- M. Hertzum and N. E. Jacobsen, "The Evaluator Effect", *International Journal of
  Human–Computer Interaction* 13(4), 2001.
- C. Wharton et al., "The Cognitive Walkthrough Method: A Practitioner's Guide" (1994).
- D. Norman, *Emotional Design* (2004); A. Walter, *Designing for Emotion* (2011).
- N. Kano et al., "Attractive quality and must-be quality" (1984).
- S. Few, *Information Dashboard Design* (2nd ed., 2013); E. Tufte, *The Visual Display of
  Quantitative Information* (2001).
- W3C, *Web Content Accessibility Guidelines 2.2* (2023); Deque axe-core 4.14
  (story probes and capture).
- B. Bach et al., *Dashboard Design Patterns* (arXiv:2205.00757).
- [report-ux.md](./report-ux.md), [maintainer-sdlc.md](./maintainer-sdlc.md),
  [report-ui/README.md](../../npm/report-ui/README.md).
