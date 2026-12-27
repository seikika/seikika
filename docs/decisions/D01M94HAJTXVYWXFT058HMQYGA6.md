---
id: D01M94HAJTXVYWXFT058HMQYGA6
decided: 2026-12-06T02:05:18Z
---

# The workspace connector is split by audience

## Decision Outcome

**`builtin:workspace` reads a local checkout and nothing else. How a parent portal finds its
children is `builtin:federation`, every portal's assessment files are `builtin:assessments`, and
facts only Seikika's own repository reads are `builtin:maintainer`, which is never released.**
One binary had served three audiences: the box's own plumbing, which the core declared three times
under different names; this repository's maintainers; and operators. An operator who wanted
checkout facts took a GitHub API client and our design-doc conventions with them, and a new fact
had nowhere to go but the workspace connector
([workspace-debundling.md](../design/workspace-debundling.md) §2).

- **Federation.** `portals`, `git` and `githubOrg` move with their records (`portal`,
  `federated-repo`, `federated-workflow`) to `seikika-connector-federation`. `federation.children`
  declares it, and the server forwards a GitHub token only to a connector whose package is
  `builtin:federation`.
- **Assessments.** The reserved `seikika-assessments` connector runs
  `seikika-connector-assessments`, with the same `assessments` and `assessmentManifest` config and
  the same `assessment` and `finding` records. Every portal needs the binary, so release installers
  and the image ship it beside the CLI.
- **Seikika's own facts.** `connector`, `standard-package`, `json-schema`, `site-page`, `example`,
  `skill`, `agent-doc` and `plugin`, and a new `doc-conventions` record with `hasStatus`,
  `hasSources` and `missingDecisions`, move to the `seikika-maintainer-facts` crate
  (`publish = false`, no dist metadata). Its binary is `seikika-connector-maintainer`, declared as
  `builtin:maintainer`, outside `crates/seikika-connector-*`, so it is not a shipped connector. The
  generic `doc` record no longer carries our conventions.
- **No silent loss.** A moved key on `builtin:workspace` is an error at start that names the
  connector that reads it now. There is no window in which it is accepted and ignored.
- **Shared parsing** (secrets and hidden text, CODEOWNERS and README facts, Markdown links, last
  commit dates, config globs) is `seikika_connect::facts`, so every connector that reports a fact
  reports the same shape.
- **Regrowth is a test.** The workspace crate asserts its exact list of record kinds.

## Consequences

Moving the remaining extractors to existing tools, and graduating `skill`, `agent-doc` and
`plugin` to standalone tools once an outside repository needs them, are steps 4 and 5 of the
design and are not decided here.

## More Information

**Status:** ✅

**Where:** [design/workspace-debundling.md](../design/workspace-debundling.md) §7,
[reference/workspace-connector.md](../reference/workspace-connector.md)
