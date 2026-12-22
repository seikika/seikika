---
title: Worked example — Find the missing release retrospective
description: Rehearse a failed release whose operator has yet to record a retrospective.
sidebar:
  label: Worked example
  order: 3
---

Release 12 failed. The authorization still supplied an owner and a revision. [Install Seikika 0.16.0](/start/versions/#build-a-tagged-example). From the root of a clone of the [v0.16.0 source](https://github.com/seikika/seikika/tree/v0.16.0), check the release's deterministic score, then run the lifecycle planner to list the judgments that are due.

```sh
seikika report packages/release-retrospective/tests --fixtures
seikika lifecycle plan --portal packages/release-retrospective/tests --at audit --fixtures
```

The scorecard shows that the release is accountable. The lifecycle audit lists `release:demo/12` beside each unanswered criterion, prints `Gate: blocked` and exits with status 1. The release operator can now use the assessment brief to record the intervention, a decision for the next release and the outcome of any prior action.

![The lifecycle audit lists release demo/12 and its three unanswered retrospective questions.](/packages/screens/release-retrospective.png)

[Package overview](/packages/release-retrospective/) · [Parameter reference](/packages/release-retrospective/reference/)
