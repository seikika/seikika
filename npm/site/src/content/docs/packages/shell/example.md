---
title: Worked example — Separate a shell warning from a formatting fix
description: "A maintainer gets a red shell check."
sidebar:
  label: Worked example
  order: 3
---

A maintainer gets a red shell check. They need to determine whether reformatting is sufficient or the script itself needs to change.

## Replay the fixture

Use a CLI built from the [fixture revision](https://github.com/seikika/seikika/tree/7985dbcf91a04a31b064322cb2a1b6cb4ea5f8cf). Run from the root of that checkout. The first command checks the fixture assertions. The second builds a report from the same records.

```sh
seikika test packages/shell/tests
seikika report packages/shell/tests --fixtures -o html --out shell-report.html
```

## Inspect the result

Open the generated report in a browser and find `shell:scripts/lint.sh` in the catalog. ShellCheck reports SC2155 on line 3 of scripts/lint.sh while the formatting rule passes. In the same fixture, scripts/format.sh passes lint but fails shfmt.

![The lint rule shows SC2155 and the source line that triggered it.](/packages/screens/shell.png)

Separate declaration and assignment in the first script. Run the recorded shfmt command on the second, then run the project’s behavior tests.

[Package overview](/packages/shell/) · [Parameter reference](/packages/shell/reference/) · [Fixture and assertions](https://github.com/seikika/seikika/tree/7985dbcf91a04a31b064322cb2a1b6cb4ea5f8cf/packages/shell/tests)
