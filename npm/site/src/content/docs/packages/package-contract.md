---
title: Package contract standards
description: Score each Seikika package you author on its contract with the portals that include it, so you can change its internals without breaking them.
sidebar:
  label: Overview
  order: 1
---

The `package-contract` package reads each Seikika package a repository
authors and scores the contract its consumers depend on: the parameters they
set, the examples they copy and the files they are told to name. Use it when
you maintain packages other teams include, and you want to change how a package
works without changing their configuration.

It supports two uses:

- **Keep consumers' configuration stable while a package changes.** The
  scorecard names each parameter default, `include:` example or copy step that
  shows consumers a script the package ships. Move the script inside the
  package, and a rewrite in another language no longer touches any consumer.
- **Check a package before publishing it.** Each package gets a score for
  typed, described and used parameters, examples that set only declared
  parameters and every required one, a SemVer version, a test portal that
  includes it as a consumer would, named prerequisites, and deprecations that
  say what replaces them.

The rules come from
[What a good Seikika package looks like](https://github.com/seikika/seikika/blob/main/docs/design/package-contract-charter.md).
The package is in the Seikika source tree and has no release yet. Pin a source
revision that contains `packages/package-contract`.

## Configure the package

You need Python 3 with PyYAML. Seikika runs the package's adapter from the
package itself, so you don't copy any file. Replace `<revision>` with the
commit you pin, and set `guides` to the directory that holds your
`<package>.md` guide pages, if you publish any.

```yaml
include:
  - package: github:seikika/seikika/packages/package-contract@<revision>
    with:
      packages: [packages/*]
      guides: docs/packages
```

Every parameter is optional. With no `with:` block it reads each directory
under `packages/` that holds a `seikika-package.yaml`, and checks the
examples in its README.

Run `seikika report .seikika --all` and look for the **Packages with a stable
contract** scorecard. Each package is an entity named `package:<path>`.
[Pin and install a package](/packages/#pin-and-install)

## Read the results

| Level | Rules |
| --- | --- |
| Bronze | Parameters typed and described, examples match the parameters, no dead parameters, SemVer version |
| Silver | Consumers never name a file the package ships, a test portal that includes it as `package: ..` |
| Gold | Each program its jobs run is named in the README, each deprecation names its replacement |

To fix `ships-its-own-code`, run the script from the fragment through the
package directory token and replace the parameter that carried its path with
ones that say what the consumer wants measured. Mark the old parameter
`deprecated:` with its replacement instead of removing it.

The **Package contracts reviewed** scorecard is advisory. It asks for a review
against the `package-contract-review` rubric, which judges what files can't
show: whether parameters name an intent, whether the adapter could be
rewritten without consumers noticing, and whether the guide states its limits.

## What it can't see

The adapter finds examples only in fenced `yaml` blocks with an `include:`
key, and copy steps only where prose says to copy a shipped file. A parameter
counts as used when a fragment reads it. It treats files under `examples/` as
templates consumers adapt, not as files the package runs.

The Seikika repository runs this package on its own packages, including this
one. [Package source and standard](https://github.com/seikika/seikika/tree/main/packages/package-contract)
