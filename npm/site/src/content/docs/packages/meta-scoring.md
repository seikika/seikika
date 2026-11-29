---
title: Meta scoring
description: Check whether a portal’s rules, fixtures, kinds, connectors and reviews support its standards.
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
