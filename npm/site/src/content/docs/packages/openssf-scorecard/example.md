---
title: Worked example — Choose a dependency pinning repair
description: "A maintainer is choosing which supply-chain check to work on before raising the repository’s baseline."
sidebar:
  label: Worked example
  order: 3
---

A maintainer is choosing which supply-chain check to work on before raising the repository’s baseline.

## Replay the fixture

Use a CLI built from the [fixture revision](https://github.com/seikika/seikika/tree/7985dbcf91a04a31b064322cb2a1b6cb4ea5f8cf). Run from the root of that checkout. The first command checks the fixture assertions. The second builds a report from the same records.

```sh
seikika test packages/openssf-scorecard/tests
seikika report packages/openssf-scorecard/tests --fixtures -o html --out openssf-scorecard-report.html
```

## Inspect the result

Open the generated report in a browser and find `openssf:Pinned-Dependencies` in the catalog. Pinned-Dependencies is six points short of ten. SAST reaches ten, while the Fuzzing rule is unknown in the fixture.

![The pinning check shows the upstream gaps behind its score.](/packages/screens/openssf-scorecard.png)

Inspect the upstream pinning details to choose a dependency to fix. Investigate what evidence Fuzzing requires before drawing a conclusion about it.

[Package overview](/packages/openssf-scorecard/) · [Parameter reference](/packages/openssf-scorecard/reference/) · [Fixture and assertions](https://github.com/seikika/seikika/tree/7985dbcf91a04a31b064322cb2a1b6cb4ea5f8cf/packages/openssf-scorecard/tests)
