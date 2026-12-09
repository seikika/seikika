# Workspace Connector Reference

**`builtin:workspace` reads a local checkout, without building it or using the network, and
reports one record per matching file, directory or fact.** Child portals and GitHub
organizations are read by `builtin:federation`, and assessment files by `builtin:assessments`
([workspace-debundling.md](../design/workspace-debundling.md)). A portal turns records into entities with a kind's `map`. This page lists its configuration and its records' fields. For a standard
over files, start from a package that configures it for you:
[`file-size`](../../packages/file-size/README.md) (lines per file) or
[`pattern-count`](../../packages/pattern-count/README.md) (matches of a regex per file).

```yaml
connectors:
  - name: workspace
    package: builtin:workspace
    runtime: in-image
    config:
      root: .
      crates: false
      files: ["web/src/**/*.ts"]
      exclude: ["**/tests/**"]
      counts: {debug: '\bconsole\.log\('}
    records: [file]
```

## Configuration

Every key is optional. Globs are over `/`-separated paths relative to `root`: `**` spans
directories, `*` and `?` don't. `target`, `node_modules`, `.git`, `dist` and `.venv` are never
walked.

Relative roots use the connector's working directory. When the connector starts inside a Git
checkout and its root resolves outside that checkout, it prints both paths in a warning on stderr.

| Key | Default | What it does |
|---|---|---|
| `root` | `.` | The checkout, relative to where the command runs |
| `exclude` | `[]` | Globs removed from every walk, whatever else matches them |
| `lastChange` | `true` | Each file's last commit date, from one `git log` over the history. `false` skips it (records have `lastChange: null`); large checkouts are much faster without it |
| `files` | `[]` | Globs: one `file` record per match |
| `docs` | `[]` | Globs: one `doc` record per Markdown match |
| `counts` | `{}` | `{name: regex}`: on `file` and `doc` records, matches per regex (`counts.<name>`); on `file` records, the line of each match (`matchLines.<name>`) |
| `captures` | `{}` | `{name: regex}`: each regex's first group, unique and sorted (`captures.<name>`) |
| `capturePrefixes` | `[]` | Names in `captures` that emit every word prefix of the first group, including overlapping matches |
| `crates` | `true` | One `crate` record per Cargo workspace member (runs `cargo metadata`; set `false` outside Rust) |
| `repo` | `false` | One `repo` record for the checkout: README, LICENSE, `.github` files, CODEOWNERS rules |
| `workflows` | `[]` | Globs: `workflow` records for GitHub Actions workflows, and `action-ref` records for the actions they use |
| `betterer` | `[]` | Globs: one `betterer` record per test in each Betterer results file |
| `packages` | `[]` | Globs: one `package-json` record per npm manifest |
| `dependencies` | `false` | One `dependency` record per direct external Cargo dependency |
| `jsWorkspace` | `false` | One `js-workspace` record: pnpm or npm workspace, lockfile, `packageManager` pin |
| `expoApps`, `storybooks` | `[]` | Globs: `expo-app` and `storybook` records ([packages/pnpm-expo](../../packages/pnpm-expo/), [packages/storybook](../../packages/storybook/)) |
| `data` | `[]` | `[{kind, globs, paths?, hashPaths?}]`: entries of YAML or JSON files as records of `kind`, each with a string `id` |

Capture values join words with hyphens. With `capturePrefixes`, a group that matches
`catalog transfer dry-run` emits `catalog`, `catalog-transfer`, and `catalog-transfer-dry-run`.

For a `data` source, `paths` lists fields whose repository-relative values
are checked for existence. `hashPaths` lists fields holding files to include
in the record's content hash. These fields accept a path or a list of paths.
A missing or unreadable file contributes a distinct marker. Targets outside
the checkout and directories are treated as unreadable. Without `hashPaths`,
the hash covers the declaration as before.

### Keys that moved

A key below stops the connector at start with an error that names the connector that reads it
now, rather than reporting nothing (`MOVED` in
[main.rs](../../crates/seikika-connector-workspace/src/main.rs)).

| Keys | Read by |
|---|---|
| `portals`, `git`, `githubOrg` | `builtin:federation` ([guide](../../npm/site/src/content/docs/connectors/federation/reference.md)) |
| `assessments`, `assessmentManifest` | `builtin:assessments`, which the core declares in every portal as `seikika-assessments` ([guide](../../npm/site/src/content/docs/connectors/assessments/reference.md)) |
| `skills`, `connectors`, `agentDocs`, `plugins`, `standardPackages`, `schemas`, `schemaSources`, `examples`, `pages`, `pageReview`, `siteDir` | `builtin:maintainer`, built from [crates/seikika-maintainer-facts](../../crates/seikika-maintainer-facts/README.md) for this repository's own portal and not released |

## Records

The external id is `<kind>:<path>` for per-file records.

| Record | Fields |
|---|---|
| `file` | `path`, `extension`, `lines`, `counts`, `matchLines`, `captures`, `lastChange` |
| `doc` | `path`, `title`, `words`, `links`, `brokenLinks`, `codeSpans`, `counts`, `captures`, `lastChange` |
| `repo` | README, LICENSE, CODEOWNERS and `.github` facts ([repo-portals.md](../design/repo-portals.md)) |
| `workflow`, `action-ref` | Triggers, permissions, timeouts, `uses:` and how each is pinned ([github-actions-standards.md](../design/github-actions-standards.md)) |
| Others | Described in the design docs that use them (`seikika describe portal .seikika` lists a portal's kinds and fields) |

`lines` counts lines as `wc -l` would, plus a last line without a newline. `matchLines` is 1-based.

## Checking a configuration

```bash
seikika connector test --name workspace --portal .seikika -- seikika-connector-workspace   # the protocol
seikika report .seikika -o failures                   # what the portal's rules make of the records
```

## Sources

- [crates/seikika-connector-workspace/src/main.rs](../../crates/seikika-connector-workspace/src/main.rs): the configuration and records, in its module comment
- [docs/design/workspace-debundling.md](../design/workspace-debundling.md): which records moved to which connector, and why
- [docs/design/seikika-for-seikika.md](../design/seikika-for-seikika.md) §3: why the connector reads files statically
