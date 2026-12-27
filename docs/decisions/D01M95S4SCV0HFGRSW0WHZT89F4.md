---
id: D01M95S4SCV0HFGRSW0WHZT89F4
decided: 2026-12-06T13:36:59Z
---

# A package's contract is its parameters, names and record shape, and Seikika scores it

## Decision Outcome

**Consumers of a Seikika package write only what they want measured.** The package's adapter, its
file names and its language are implementation. The charter is
[package-contract-charter.md](../design/package-contract-charter.md).

1. **Fragments run shipped code through `${seikika:package}`.** The loader substitutes the token
   with the package directory as Seikika resolved it, as it does `${seikika:portal}`
   ([packages.md](../design/packages.md) §3). A consumer no longer copies `list-tasks.py` or
   `check-shell.py`, or passes its path as a `command` parameter, and `seikika.lock` pins the
   script with the rest of the package. Rejected: a `files:` list the loader copies into the
   portal. A copy can drift from the lock, and the consumer would still see the file names.
2. **A parameter names an intent.** A `command` parameter remains only where the consumer owns the
   program, such as a lint tool for `sarif` or a readiness script for `sre`. There, the record
   shape is the contract.
3. **A parameter can be retired with `deprecated: <what replaces it>`.** The loader already
   ignores unknown keys in a parameter declaration, so this needs no loader change. A deprecated
   parameter still validates for consumers who set it, and `no-dead-parameters` exempts it.
4. **The `package-contract` package measures the charter.** It is a tool in the box: an adapter
   reads each package's manifest, fragments, README and guide and prints NDJSON, and a scorecard
   and a rubric score it. Seikika for Seikika includes it over `packages/*`, including its own
   directory.
5. **`task-runner` moves first.** Its `command` parameter becomes `root` and `stages`, and it runs
   `list-tasks.py` from its own directory. It has not been released, so no consumer migrates.
   Other packages that leak a script (`shell`, `infrastructure`, `local-code-review`) are tracked
   by the scorecard. Each will move in its own change, with the old parameter deprecated rather than
   removed.

## Pros and Cons of the Options

Rejected:
- **Extending the maintainer connector's `standard-package` record instead.** The checks apply to
  any repository that authors packages, so they ship as a package other repositories can include.
- **Scoring parameter names automatically for intent.** A name such as `command` is sometimes
  right (point 2). The rubric's `names-intent` criterion judges it instead.
