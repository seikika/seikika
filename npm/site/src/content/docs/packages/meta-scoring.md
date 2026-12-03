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

## Add the package

Use a current Seikika source build with the Workspace and Runner connectors. From a repository that
has a `.seikika/seikika.yaml` manifest, copy the package into your portal.

```sh
seikika vendor /path/to/seikika/packages/meta-scoring --portal .seikika
```

```yaml
include:
  - package: packages/meta-scoring
    with:
      owner: group:platform
```

## Find the checks before editing a standard

From the Seikika checkout root, look up the YAML file that owns the change. This example uses `jq` to show just the assignments for one rule in the public site standard.

```sh
seikika skills preflight .seikika/standards/site.yaml --portal .seikika |
  jq --arg id 'rule:seikika/maintainer-site/titled' '{
    scorecards: [.scorecards[] | select(.entity == $id) | .name],
    rubrics: [.rubrics[] | select(.entity == $id) | .name]
  }'
```

The rule is scored by `meta-rule` and `review-rule`, with an editorial brief under `rule-quality`. Its parent scorecard has its own checks and the `scorecard-quality` rubric. Read the full matching row for the rules, owner, track and brief command. Use `standardSource.definitions` to find the entity IDs and the location of each definition in the source file.

In your portal, pass the root manifest or a local fragment named by its file includes. For a proposed fragment covered by an include glob, preflight lists the possible checks as pending. Save the definitions and rerun to find their assignments. Fixtures, assessment files and unrelated YAML receive no assignments through this mechanism. It recognizes the meta package’s literal `seikika describe portal` runner job for the selected portal.

## Verify a standard

Run `seikika validate .seikika`, `seikika test .seikika` and `seikika report .seikika -o failures`
from the repository root. The `meta-rule` card checks fixture coverage. The strongest evidence
includes a passing fixture and a failing fixture, with assertions that require each outcome.

Use `seikika assess brief <id> --portal .seikika` to review whether a rule measures the intended
behavior. Record the verdict with its sources, then run `seikika assess check .seikika`. Reviews
remain advisory, and a failing verdict stays visible when the definition changes. [Manage assessments](/operators/assessments/)

## Review the advice a standard gives

Start with one published rule and the decision a consumer uses it to make. Ask an agent in a fresh checkout to predict the result for an ordinary input, a violation and a plausible exception. Have them run the examples and act on the failure using only the published instructions. Keep their prediction, the observed result and the artifact they repaired. When agents interpret coverage differently, preserve their predictions and the actual results for the author. Treat these trials as evidence for the next revision.

Use the existing **rule-quality** rubric to review the match between the check and its intent, how easily it can be gamed, whether the fix works, and why the threshold was chosen. Use **scorecard-quality** to review the audience, progression between levels, missing requirements and whether a reader can act on the evidence. A generated skill can make the procedure easier to find. The saved examples and their results support the judgment. [Assessment workflow](/operators/assessments/)

For a package intended for reuse, ask separately what has been demonstrated outside its own fixtures. Good Standard, Bad Standard publishes evidence for definition, measurement, conformance, CI enforcement, first run, independent adoption, agent guidance and agent portability. Its public rubric even scores itself. It leaves adoption and portability unknown until there is independent evidence for each claim. Package authors can use these questions to plan a consumer trial and record the limits of their evidence. [Community rubric self-assessment](https://goodstandardbadstandard.com/standards/community-rubric/) · [Compatibility cases and grader](https://goodstandardbadstandard.com/compatibility/)

## Review the rubrics agents judge with

A rubric decides every verdict made with it, so review it like a rule. `meta-rubric` checks what a tool can see: a description, at least one assessment, guidance that names an outcome and a condition, and a passing and a failing example for each criterion. The **rubric-quality** rubric asks what it cannot see. Can an assessor answer each criterion from the sources the rubric names? Does each criterion ask one question, with guidance that says what counts as fail and examples near that line? Do the criteria cover the subject’s known risks without repeating a deterministic rule? When real assessments pass a criterion every time, is that because the subjects meet it? `review-rubric` reports those reviews the way `review-rule` does: an open finding is none, a current review is silver, and gold needs a clean, cited review that another assessor has checked.

From the Seikika checkout root, brief a rubric review in Seikika for Seikika:

```sh
seikika assess brief rubric:seikika/rule-quality --portal .seikika --skip runner,github-actions
```

The brief lists the criteria, the rubric’s facts (including `unguided`, `oneSided` and `alwaysPass`) and the file to write under `assessments/rubric-quality/`. Run `seikika assess check .seikika` after saving it. If the brief reports that the entity is not found, check that the portal includes meta-scoring 0.6.0 or later.
