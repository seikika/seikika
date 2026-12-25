---
title: Worked example — Find what ties consumers to a package's files
description: "A package author finds why a package fails the package-contract scorecard and which fix moves it up."
sidebar:
  label: Worked example
  order: 3
---

A package author wants to rewrite a package's adapter in another language, and
needs to know first which consumer settings would break.

## Replay the fixture

The fixture is the output of `inspect-packages.py` for a small repository with
five packages:

- one at gold that follows the charter
- one at silver that runs a program its README doesn't name
- one at bronze that tells consumers to copy its script
- two at none: one with no example, and one that leaks its adapter

[Install Seikika 0.17.0](/start/versions/#build-a-tagged-example) and run these commands from the root of
a clone of the [v0.17.0 source](https://github.com/seikika/seikika/tree/v0.17.0).
The first command checks the fixture assertions. The second builds a report
from the same records.

```sh
seikika test packages/package-contract/tests
seikika report packages/package-contract/tests --fixtures -o html --out report.html
```

The first command ends with `11 passed, 0 failed`.

## Inspect the result

Open the report in a browser and find `package:pkg-fixture/leaky` in the catalog.
It is at none on **Packages with a stable contract**. `parameters-described`
fails with `mode: no checked type` and `command: no description`, and
`examples-match-contract` lists the README example that sets an undeclared
`extra` and the guide example that omits the required `command`.

![The leaky package's rules on the contract scorecard, with the failing evidence for each.](/packages/screens/package-contract.png)

Open **Ships its own code**: `ships-its-own-code` fails with
`collect.mjs is named in consumer config or a copy step`. The README tells
consumers to copy `collect.mjs` and pass its path as `command`, so a rewrite of
that script would change every consumer's include. Compare
`package:pkg-fixture/good`, which runs its adapter from the package directory and
reaches gold.

[Package overview](/packages/package-contract/) · [Parameter reference](/packages/package-contract/reference/) · [Fixture and assertions](https://github.com/seikika/seikika/tree/v0.17.0/packages/package-contract/tests)
