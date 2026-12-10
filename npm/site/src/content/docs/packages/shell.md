---
title: Shell script standards
description: Ratchet ShellCheck findings and shfmt formatting and run shell behavior tests with Bats.
sidebar:
  label: Overview
  order: 1
---

The `shell` package checks each selected shell source for ShellCheck warnings
and errors and for shfmt formatting with two spaces and indented case arms.
Bats runs as a separate CI step and checks script behavior.

## Configure the package

You need the [published Seikika CLI](/start/install/) with the
[Runner connector](/connectors/runner/). Set `files` to the Git pathspecs of
your maintained shell sources. Without it, the package checks every `.sh` file.
Seikika runs the package's own adapter, which needs `python3` and `git` on
PATH.

```yaml
include:
  - package: github:seikika/seikika/packages/shell@v0.10.0
    with:
      files: ["scripts/*.sh"]
```

If your portal still sets `command`, replace it with `files`. The pathspecs
after `check-shell.py` in a `command` value keep working until the next major
version.

From your checkout root, follow the package install steps and run
`seikika report .seikika --all`. Look for the **Shell script quality** scorecard
and confirm that it lists the scripts you selected. Failed records include
the ShellCheck finding or the shfmt command to apply the standard.
[Pin and install a package](/packages/#pin-and-install)

## Gate behavior in CI

Use the Seikika ratchet for lint and formatting. Run these commands in a
required CI job with the same shfmt and Bats versions shown by
`seikika doctor .seikika`.

```sh
shfmt -i 2 -ci -d tests/shell/*.bats
bats tests/shell
```

Add regression tests for behavior changes using temporary directories and
local substitutes for external dependencies. Assert both exit status and
observable output or side effects. [Package source and standard](https://github.com/seikika/seikika/tree/main/packages/shell)
