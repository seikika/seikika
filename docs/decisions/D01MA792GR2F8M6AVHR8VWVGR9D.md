---
id: D01MA792GR2F8M6AVHR8VWVGR9D
decided: 2026-12-19T13:50:14Z
---

# Retire the workspace connector and preserve checkout sources

## Decision Outcome

The connector maintainers amend [the earlier split](D01M94HAJTXVYWXFT058HMQYGA6.md).
Keep existing checkout source names, record kinds and external IDs when loading older portals.
Those three fields form the [stored key](../../crates/seikika-store/migrations/0001_inputs.sql).

**Boundary.** Packages choose a measurement command and its scope. Each tool
prints NDJSON without the portal. The runner handles process execution, refresh and
snapshot delivery. Only the frozen adapter knows how to translate prior declarations.
It accepts fixed commands and rejects user-defined jobs. Independent tools may walk
the checkout more than once. Package upgrades that change inventory source names
require an explicit adoption decision. Older package pins retain their provenance.

## Pros and Cons of the Options

**Alternatives.** Embedding the analyzers in the runner tied package evolution to a
connector change. Replacing them with linters without comparing their observations
would change evidence. Publishing a crate per measurement added seven releases to the workspace
without giving operators independent versions. A new crate needs an independent
compilation, dependency or distribution requirement.

## Consequences

**Distribution.** One utility, `seikika-facts`, shares Git path selection,
YAML decoding, file and manifest readers, and Cargo metadata. The Expo, Storybook
and GitHub Actions packages own their Node scripts and can change independently.
Only older declarations and starter pins use the frozen native readers under
`src/legacy`, so those operators need no new runtime. Keep Betterer there until
a package needs it. Compare the scripts and native readers on shared examples
before changing a package contract.

## Confirmation

**Evidence.** The [trace test](../../scripts/test_checkout.py) compares the runner with a capture
from revision `6e69db01`. It covers a complete snapshot, requested kinds, refresh, missing records,
deletion and malformed data. The [migration guard](../../.seikika/guards/workspace-debundling.yaml)
checks the source identity and the command boundary. Reopen the decision if a consumer needs
different isolation or the compatibility path changes an observation. Direct invocations of the
old executable must switch to the [runner](../reference/workspace-connector.md).
