---
title: Worked example — Distinguish a test error from a rejection
description: Replay four mutation records and identify the assertion that needs repair.
sidebar:
  label: Worked example
  order: 3
---

A package author sees a failed test after a rule edit. Before trusting
that failure, check whether the assertion returned false or failed to run.

## Replay the fixture

From the root of a [Seikika source checkout](https://github.com/seikika/seikika)
with the matching CLI on PATH, run the fixture checks and open `report.html`.

```sh
seikika test packages/fixture-sensitivity/tests
seikika report packages/fixture-sensitivity/tests --fixtures -o html --out report.html
```

## Inspect the result

Find `mutation:demo/error/true`. A subject changed decision and an assertion
raised an error. The edit earns Silver. The last rule shows the assertion
that failed to evaluate.

![The mutation falls short of Gold because the assertion returned an error.](/packages/screens/fixture-sensitivity.png)

Compare `mutation:demo/caught/true`. This time a test returned false in the
same set as a changed decision. That edit earns Gold. The other two cases
show a changed decision that went unnoticed and an edit with no witness.

[Package overview](/packages/fixture-sensitivity/) ·
[Parameter reference](/packages/fixture-sensitivity/reference/)
