---
title: Worked example — Plan a split for a growing module
description: "A maintainer reviews a module that already exceeds the team’s 800-line limit."
sidebar:
  label: Worked example
  order: 3
---

Your team agreed on an 800-line limit. A module already exceeds it. How many lines would you need to move out to bring it back under the team’s limit?

## Replay the fixture

[Install Seikika 0.22.0](/start/versions/#build-a-tagged-example) and check out the [v0.22.0 source](https://github.com/seikika/seikika/tree/v0.22.0). From the repository root, test the fixture and build a report from the same records.

```sh
seikika test packages/file-size/tests
seikika report packages/file-size/tests --fixtures -o html --out report.html
```

## Inspect the result

Open the generated report in a browser and find `module-size:src/big.rs` in the catalog. The report counts 1,070 lines in src/big.rs, or 270 over the limit. The file at the limit passes and the generated file with an exemption is skipped.

![The size rule records 1,070 lines and a 270-line excess in the fixture module.](/packages/screens/file-size.png)

Use the 270-line excess to scope the split. After the change, check the campaign again to see whether the team reduced the total.

[Package overview](/packages/file-size/) · [Parameter reference](/packages/file-size/reference/) · [Fixture and assertions](https://github.com/seikika/seikika/tree/v0.22.0/packages/file-size/tests)
