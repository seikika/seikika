# seikika-maintainer-facts

Facts about Seikika's own repository that no operator reads, for
[Seikika for Seikika](../../.seikika/README.md): the connector crates we ship, our standard
packages, JSON Schemas, public docs pages, example write-ups, agent skills, agent instruction
files, plugins, and this repository's design-doc conventions. It was part of
`seikika-connector-workspace` until
[workspace-debundling.md](../../docs/design/workspace-debundling.md) moved it here.

This is a jig on the maintainer's bench, not a tool in the box: it is not released
(`publish = false`, no cargo-dist metadata), and it lives outside `crates/seikika-connector-*`,
so it is not one of the connectors `maintainer-connector` scores or the docs site lists. Its
binary is `seikika-connector-maintainer`, which this repository's portal declares as
`builtin:maintainer`. Build it with `cargo build` or `scripts/self-portal.sh`.

## Records

| Record | Config key | What it reports |
|---|---|---|
| `connector` | `connectors` | Package, protocol, test and public guide facts for the first-party connector scorecard ([connector standards](../../docs/design/connector-standards.md#3-the-catalog)) |
| `standard-package` | `standardPackages` | Manifest `path`, `name`, `version` and `publicGuide`, null when the guide is missing, a draft or hidden from the sidebar ([package directory decision](../../docs/decisions/D01M8CRS50G5086P5DCFQN636BA.md)) |
| `json-schema` | `schemas`, `schemaSources` | Dialect, id, and whether a file in `schemaSources` names the schema |
| `site-page` | `pages`, `siteDir`, `pageReview` | Title, sidebar reach, links, secret shapes, `contentHash`, and the writing-review fields below |
| `example` | `examples` | Links and the command that checks the write-up |
| `skill` | `skills` | Agent Skills frontmatter checks and the counts `maintainer-skill` thresholds |
| `agent-doc` | `agentDocs`, `workflows` | Links, commands, size, and whether each check command runs in CI |
| `plugin` | `plugins` | Agent Plugins 1.0.0 manifest and `mcp.json` facts |
| `doc-conventions` | `docs` | `hasStatus`, `hasSources` and `missingDecisions` for each Markdown file; the `Doc` kind merges them by path with the workspace connector's `doc` record |

A site page always exposes `contentHash`, the first 12 hexadecimal digits of the SHA-256 digest of
its source. To version editorial reviews, set `pageReview` to a file with a `guide` path and a
`pages` object. Each key in `pages` is a page source path; its value is an array of evidence
paths, relative to the checkout root ([writing scope](../../.seikika/writing-scope.json)). A
published page in scope exposes `writingApplicable`, the sorted `writingInputs` and a
`writingHash` derived from their paths and contents. Missing or empty inputs appear in
`writingMissingEvidence`.

`skill`, `agent-doc` and `plugin` would help any repository that keeps agent skills or
instruction files. Each moves to a standalone tool once a repository outside Seikika needs it
([workspace-debundling.md](../../docs/design/workspace-debundling.md) §3.3).

```sh
seikika connector records --portal .seikika --name maintainer
```
