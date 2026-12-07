---
title: Worked example — Find the missing release retrospective
description: Rehearse a failed release whose operator has yet to record a retrospective.
sidebar:
  label: Worked example
  order: 3
---

Release 12 failed. The authorization still supplied an owner and a revision. From the root of the [v0.7.0 checkout](https://github.com/seikika/seikika/tree/v0.7.0), use the matching CLI to inspect its deterministic score, then ask the lifecycle planner which judgments are due.

```sh
seikika report packages/release-retrospective/tests --fixtures
seikika lifecycle plan --portal packages/release-retrospective/tests --at audit --fixtures
```

The scorecard identifies an accountable release. The lifecycle audit names `release:demo/12` beside each unanswered criterion and exits with status 1. The release operator can now use the assessment brief to record the intervention, a decision for the next release and the outcome of any prior action.

![The lifecycle audit names release demo/12 and its three unanswered retrospective questions.](/packages/screens/release-retrospective.png)

[Package overview](/packages/release-retrospective/) · [Parameter reference](/packages/release-retrospective/reference/)
