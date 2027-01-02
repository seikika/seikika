---
title: Worked example — Choose a dependency pinning repair
description: "Before you raise the repository’s baseline, read the reasons behind its OpenSSF Scorecard results. Which supply chain check would you tackle first?"
sidebar:
  label: Worked example
  order: 3
---

A maintainer is choosing which supply-chain check to work on before raising the repository’s baseline.

## Replay the fixture

[Install Seikika 0.23.0](/start/versions/#build-a-tagged-example) and check out the [v0.23.0 source](https://github.com/seikika/seikika/tree/v0.23.0). From the repository root, test the fixture and build a report from the same records.

```sh
seikika test packages/openssf-scorecard/tests
seikika report packages/openssf-scorecard/tests --fixtures -o html --out report.html
```

## Inspect the result

Open the generated report in a browser and find `openssf:Pinned-Dependencies` in the catalog. Pinned-Dependencies is six points short of ten. SAST reaches ten, while the Fuzzing rule is unknown in the fixture.

![The pinning check shows the upstream gaps behind its score.](/packages/screens/openssf-scorecard.png)

Inspect the upstream pinning details to choose a dependency to fix. Investigate what evidence Fuzzing requires before drawing a conclusion about it.

[Package overview](/packages/openssf-scorecard/) · [Parameter reference](/packages/openssf-scorecard/reference/) · [Fixture and assertions](https://github.com/seikika/seikika/tree/v0.23.0/packages/openssf-scorecard/tests)
