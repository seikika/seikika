---
title: Meta scoring
description: Check whether a portal’s rules, fixtures, kinds, connectors and reviews support its standards.
sidebar:
  label: Overview
  order: 1
---

Run the same checks on a portal’s own definitions that it runs on the work it catalogs. The package
generates catalog entities from the manifest, reads the portal’s fixture assertions and tracks the
review evidence behind its scorecards.

## Review your first standard

In Seikika 0.17.0, `seikika init --yes` includes the matching package
and opts in to its author reviews. Inspect the pinned package and its `reviews.json` before
using them. For a manual include, set `reviews: true` alongside `package` only when your
CLI and package support this option. Omit it to rely on local reviews alone.

After installation run `seikika test .seikika`. The starter exercises a working page and a
broken link. Try deleting the link. The link check can pass even though the reader lost a
necessary step. Restore the destination and ask a reviewer to follow the page.

Run `seikika assess check .seikika --queue --with-briefs` to see open work. A current author
review can contain a failure. Read its evidence before publishing. A local review takes
precedence. Changing a threshold withdraws the matching package review. Your team still
reviews the portal and the cards it writes.

The publisher maintains inherited reviews. The local review budget counts your
assessment files, including shared directories and stale overrides. To satisfy
`meta-rubric/in-use`, assess a local subject with the rubric.

## Add the package

You need the [published Seikika CLI](/start/install/) with the Runner connector and the
`seikika-meta-signals` binary from the same release. Set `SEIKIKA` to a clone of the Seikika source at
`v0.17.0`. From a repository that has a `.seikika/seikika.yaml` manifest, copy the package into your portal.

```sh
seikika vendor "$SEIKIKA/packages/meta-scoring" --portal .seikika
```

```yaml
include:
  - package: packages/meta-scoring
    with:
      owner: group:platform
```

## Find the checks before editing a standard

From the Seikika checkout root, look up the YAML file that owns the change. This example uses `jq` to show only the assignments for one rule in the public site standard.

```sh
seikika skills preflight .seikika/standards/site.yaml --portal .seikika |
  jq --arg id 'rule:seikika/maintainer-site/titled' '{
    scorecards: [.scorecards[] | select(.entity == $id) | .name],
    rubrics: [.rubrics[] | select(.entity == $id) | .name]
  }'
```

The rule is scored by `meta-rule`. Agents judge it as part of its parent scorecard, under the `scorecard-quality` rubric, and `review-scorecard` reports the result. Read the full matching row for the rules, owner, track and brief command. Use `standardSource.definitions` to find the entity IDs and the location of each definition in the source file.

In your portal, pass the root manifest or a local fragment named by its file includes. For a proposed fragment covered by an include glob, preflight lists the possible checks as pending. Save the definitions and rerun to find their assignments. Fixtures, assessment files and unrelated YAML receive no assignments this way. Preflight recognizes the meta-scoring package's runner job that runs `seikika describe portal` on the selected portal.

## Verify a standard

Run `seikika validate .seikika`, `seikika test .seikika` and `seikika report .seikika -o failures`
from the repository root. The `meta-rule` card checks fixture coverage. The strongest evidence
includes a passing fixture and a failing fixture, with assertions that require each outcome.

Use `seikika assess brief scorecard:<portal>/<name> --portal .seikika` to review whether a
scorecard's rules measure the intended behavior. Record the verdict with its sources, then run `seikika assess check .seikika`. Reviews
remain advisory, and a failing verdict stays visible when the definition changes. [Manage assessments](/operators/assessments/)

## Review the advice a standard gives

Start with one published rule and the decision a consumer uses it to make. Ask an agent in a fresh checkout to predict the result for an ordinary input, a violation and a plausible exception. Have them run the examples and act on the failure using only the published instructions. Keep their prediction, the observed result and the artifact they repaired. When agents interpret coverage differently, preserve their predictions and the actual results for the author. Treat these trials as evidence for the next revision.

Use the **scorecard-quality** rubric to review a scorecard and its rules in one assessment. It asks whether the scorecard measures one concern and covers it. For its rules, it asks whether each check measures its intent, how easily it can be gamed, whether the fix leads to a pass and why each rule sits at its level. The assessor names each rule that fails, so a rule edit makes one assessment due, not one per rule. A generated skill can make the procedure easier to find. The saved examples and their results support the judgment. [Assessment workflow](/operators/assessments/)

For a package intended for reuse, assess the definition, measurement, conformance checks, CI enforcement, first run, independent adoption, agent guidance and agent portability separately. Record adoption and portability as unknown until you have independent evidence for those claims. Use these questions to plan a consumer trial and record the limits of its evidence.

## Review the rubrics agents judge with

Every verdict made with a rubric depends on it, so review a rubric before its assessments. `meta-rubric` checks what a tool can see: a description, at least one assessment, guidance that names an outcome and a condition, and a passing and a failing example for each criterion. It also scans each question for something a rule could decide, such as a count, a pattern or a field the kind already has, and fails the criterion at silver (`judgement-only`). The **rubric-quality** rubric asks what it cannot see. Can an assessor answer each criterion from the sources the rubric names? Does each criterion ask one question, with guidance that says what counts as fail and examples near that line? Do the criteria cover the subject’s known risks without repeating a deterministic rule? When real assessments pass a criterion every time, is that because the subjects meet it? `review-rubric` scores those reviews the same way as `review-scorecard`. An open finding scores none, and a current review scores silver. Gold needs a clean, cited review with no doubts.

From the Seikika checkout root, brief a rubric review in Seikika for Seikika:

```sh
seikika assess brief rubric:seikika/scorecard-quality --portal .seikika --skip runner,github-actions
```

The brief lists the criteria, the rubric’s facts (including `unguided`, `oneSided` and `alwaysPass`) and the file to write under `assessments/rubric-quality/`. Run `seikika assess check .seikika` after saving it. If the brief reports that the entity is not found, check that the portal includes meta-scoring 0.6.0 or later.

## Ask whether the portal has good meta-standards

The root of a portal's standards is one `Portal` entity. `seikika describe portal` builds it from the records it already emits. Its facts count the nodes in each family and list the families that no scorecard covers. They list each track with its goal documents, each rubric with what it costs and has found, and the waivers and campaigns. When the describe command passes `--results`, they add each meta card's committed levels and each campaign's shortfall. `meta-portal` checks the structure. The **portal-quality** rubric asks what the structure leaves open. Do the scorecards measure the portal's goals? Is every concern that needs judgement judged somewhere, as high as it can be? Are the costly rubrics' findings acted on? Do the waivers and campaigns say how they end?

From the Seikika checkout root:

```sh
seikika assess brief portal:seikika --portal .seikika --skip runner,github-actions
```

The brief is a few kilobytes for the whole graph. It instructs the assessor to open a rule, field or assessment only to cite a finding. The root's version depends only on the graph's shape, so assessing the root or anything under it does not make the root due again. [Standards graphs](https://github.com/seikika/seikika/blob/main/docs/design/standards-graph.md)

The brief also lists inputs the assessor would otherwise count by hand:

| Fact | What it holds |
|---|---|
| `gatedBy` | The meta rule that already checks each fact. Cite its level rather than judging the fact again |
| `rollUps` | For each rubric on a kind with a to-one parent, the share of (parent, criterion) pairs on which every assessed sibling got the same verdict. Only a rubric at or above the `rollUpAgreement` parameter (80) is a candidate to judge at its parent |
| `owners` | Per family, how many scorecards, tracks and campaigns the portal owner owns |
| `deferredToJudgement` | Rationale sentences that say a check is not gated or takes judgement |

`portal-quality` applies only to portals in `reviewScope`, so an example portal the manifest describes isn't reported as missing an assessment.

## Check that waivers end

A waiver needs an `expires:` day, and `seikika validate` rejects a waiver without one. `until:` can pin files by SHA-256. After its expiry, or once a pinned file changes, the waiver no longer applies. The rule fails again, the ratchet blocks the change, and the command prints a line such as `WARN waiver for quality/tested on thing:b (D…) no longer applies: pinned.txt changed`. `seikika describe portal` emits one `waiver` record per waiver, and **meta-waiver** scores it:

| Rule | Level | Passes when |
|---|---|---|
| `not-lapsed` | bronze | The waiver is not past its expiry, and no pinned file changed |
| `still-needed` | silver | The waived rule still fails in the committed results. Without `--results`, the rule is unknown |
| `bounded` | silver | It ends at most `waiverMaxDays` (180) after its decision's `decided:` day |
| `mitigated-is-checked` | gold | A `category: mitigated` waiver's `mitigations` all pass on the entity |

A new waiver usually meets results from before the failure it accepts. If those results already score another waiver of the same portal, `still-needed` passes until you update them, then judges the new one. For a portal's first waiver, update the results twice.

Keep `newEntitiesAtLeast` for **meta-waiver** below `gold`, as the package sets it. At `gold` the results leave out waivers that pass, so an unneeded one looks new each time and is never reported.

## Check that teams can contest a standard

The **meta-voice** card reads the portal's rebellion charter (`rebellion-policy.json`) and case journal. The card is advisory and is left out of the ratchet, because whether a case is overdue depends on the date.

| Rule | Level | Passes when |
|---|---|---|
| `charter-adopted` | bronze | The charter exists and every assignment names a steward, an appeal owner and both deadlines |
| `answered-on-time` | silver | No open case is past its acknowledge or decide deadline |
| `rules-heard` | gold | At least one case has been answered, and no rule is waived or rejected on more than `contestedRulePercent` (10) of its entities |

An empty journal stops at silver, because it looks the same whether nobody disagrees or nobody files a case. Check a charter with `seikika rebellion assignments --portal .seikika`. [Root findings](https://github.com/seikika/seikika/blob/main/docs/design/root-findings.md)
