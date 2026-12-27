---
title: Worked example — Find an unfinished rollout
description: Check why a recorded assessment still leaves work open.
sidebar:
  label: Worked example
  order: 3
---

A team has reviewed its implementation. Can a maintainer tell which decisions
are still open? From the source checkout containing the package, run the
matching Seikika CLI.

```sh
seikika test packages/repo-adoption/tests
seikika report packages/repo-adoption/tests --fixtures -o html --out report.html
```

Open `report.html`, open **Meta-standard Scorecards** and select **Repository onboarding**.
Only `portal:healthy` reaches gold. Compare it with `portal:partial`.
Both have a current assessment. The second still needs evidence for component
coverage, connector reuse, missing facts and regression feedback.

![Repository onboarding results showing one of seven fixture portals at gold and six without a level.](/packages/screens/repo-adoption.png)

## Try the repair in a checkout

Run `python3 -B scripts/repo-adoption-trial.py` from the same checkout with
Git, the CLI, its connectors, `seikika-facts` and `seikika-meta-signals`
on PATH. The trial vendors packages in temporary copies of the starter and
nested monorepo. Watch the TypeScript assignment close the file gap while a
synthetic review keeps the skipped web check visible. After reaching gold,
the trial narrows the file selector. The web file still has an assignment,
but its missing score reopens execution coverage. Restoring the selector
recovers gold. The trial then adds an unassigned Python file.
It then breaks a quote to verify that the earlier approval loses credit.

[Package overview](/packages/repo-adoption/) · [Parameter reference](/packages/repo-adoption/reference/)
