---
title: Workspace connector configuration
description: Settings, defaults, permissions and operating limits for the Workspace connector.
sidebar:
  label: Configuration
  order: 2
---

In `seikika.yaml`, find the entry for this connector and put these settings under `config`.

[Connector overview](/connectors/workspace/) · [Worked example](/connectors/workspace/example/)

## Settings

Starting with 0.17, packages run standalone measurement tools through the runner. The runner accepts `inspect: true` for compatibility. Earlier releases use `builtin:workspace`. The CLI translates older manifests automatically. All other settings are optional. Globs are over `/`-separated paths relative to `root`: `**` spans
directories, `*` and `?` don't. `target`, `node_modules`, `.git`, `dist` and `.venv` are never
walked.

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
| `packages` | `[]` | Globs for npm manifests: one `package-json` record per `package.json` |
| `dependencies` | `false` | One `dependency` record per direct external Cargo dependency |
| `jsWorkspace` | `false` | One `js-workspace` record: pnpm or npm workspace, lockfile, `packageManager` pin |
| `expoApps`, `storybooks` | `[]` | Globs: `expo-app` and `storybook` records ([Expo](https://expo.dev/), [Storybook](https://storybook.js.org/)) |
| `data` | `[]` | `[{kind, globs, paths?, hashPaths?}]`: entries of YAML or JSON files as records of `kind`, each with a string `id` |

Capture values join words with hyphens. With `capturePrefixes`, a group that matches
`catalog transfer dry-run` emits `catalog`, `catalog-transfer`, and `catalog-transfer-dry-run`.

### Nested settings

| Setting | Default or requirement | How to use it |
| --- | --- | --- |
| `data[].kind`, `data[].globs` | Kind required, globs default to empty | Read matching YAML or JSON lists (or a `records` array). Each entry needs a string `id`. |
| `data[].paths`, `data[].hashPaths` | `[]` | Field names holding paths to check for existence or files to include in the record hash. |
| `data[].commands`, `data[].ci`, `data[].naming` | `[]` | Field names holding commands to resolve, paths to look for in CI, or documents expected to mention the entry’s name. |

### Settings that moved

In 0.7.0, some keys moved out of the Workspace connector:

- The child-portal and organization keys (`portals`, `git`, `githubOrg`) moved to the [Federation connector](/connectors/federation/).
- The assessment keys (`assessments`, `assessmentManifest`) moved to the [Assessments connector](/connectors/assessments/).
- The keys that score Seikika’s own repository (`skills`, `connectors`, `agentDocs`, `plugins`, `standardPackages`, `schemas`, `schemaSources`, `examples`, `pages`, `pageReview`, `siteDir`) moved to the maintainer connector. Seikika uses that connector only on its own repository and does not release it.

A Workspace connector configured with one of these keys stops at start, and its error message gives the name of the connector that now reads the key.

## Read matching files

Install the CLI, `seikika-connector-runner` and `seikika-facts` from the same release (0.17 or later). Start in a checkout with a portal manifest and at least one Markdown file under `docs/`. [Install a connector](/start/install/#install-a-connector) · [Repo portal quickstart](/start/quickstart/)

Add this entry to the `connectors` list in `seikika.yaml`. The `**` pattern includes nested directories.

```yaml
connectors:
  - name: workspace
    package: builtin:runner
    runtime: in-image
    config:
      localOnly: true
      jobs:
        - name: markdown
          command: [seikika-facts, files, --json]
          parse: ndjson
          kinds: [file]
          jsonArg: {files: ["docs/**/*.md"]}
    records: [file]
```

From the checkout root, read the records. If your manifest is in `.seikika/`, pass `--portal .seikika` in place of `--portal .`.

```bash
seikika connector records --portal . --name workspace
```

Look for a `file` record with an external ID such as `file:docs/setup.md`. Its data includes the path and line count. The connector can resync a full set of records and refresh by external ID.

## Choose other inputs

Set `docs` to Markdown file patterns for `doc` records with links and other document facts. Set `repo: true` to collect facts about the README, license, and repository settings. Use a separate `seikika-facts cargo` job for Cargo workspace members. The reference lists every option, including dependency and workflow records. [Workspace configuration and record reference](https://github.com/seikika/seikika/blob/main/docs/reference/workspace-connector.md)

Workspace reads the local tree and never uses the network. To read child portals or score a GitHub organization, use the [Federation connector](/connectors/federation/).

## Troubleshoot missing records

- If no files match, check your working directory, `root`, and any `exclude` patterns. Patterns are relative to `root`.
- If Cargo metadata fails on a checkout without a Cargo workspace, set `crates: false`. On a Rust project, check that Cargo is on the path and that `cargo metadata` runs in the checkout.
- If your report lacks entities, check that your manifest declares the emitted kinds and maps their fields. [Portal manifest reference](/operators/manifest/)

[File measurement source](https://github.com/seikika/seikika/tree/main/crates/seikika-facts/src) · [Portal manifest](/operators/manifest/)
