---
title: Workspace connector configuration
description: Settings, defaults, permissions and operating limits for the Workspace connector.
sidebar:
  label: Configuration
  order: 2
---

Use these settings in the connector’s `config` object in `seikika.yaml`. These settings describe the 0.2 source track. [Connector overview](/connectors/workspace/) · [Worked example](/connectors/workspace/example/)

## Settings

Every key is optional. Globs are over `/`-separated paths relative to `root`: `**` spans
directories, `*` and `?` don't. `target`, `node_modules`, `.git`, `dist` and `.venv` are never
walked.

| Key | Default | What it does |
|---|---|---|
| `root` | `.` | The checkout, relative to where the command runs |
| `exclude` | `[]` | Globs removed from every walk, whatever else matches them |
| `lastChange` | `true` | Each file's last commit date, from one `git log` over the history. `false` skips it (records have `lastChange: null`); large checkouts are much faster without it |
| `files` | `[]` | Globs: one `file` record per match |
| `units` | `[]` | File names that mark a package, such as `package.json`. `file` and `package-json` records gain `unit` (the deepest such directory holding the file) and `unitAndBelow` (that unit and the units nested in it) |
| `docs` | `[]` | Globs: one `doc` record per Markdown match |
| `counts` | `{}` | `{name: regex}`: on `file` and `doc` records, matches per regex (`counts.<name>`); on `file` records, the line of each match (`matchLines.<name>`) |
| `captures` | `{}` | `{name: regex}`: each regex's first group, unique and sorted (`captures.<name>`) |
| `crates` | `true` | One `crate` record per Cargo workspace member (runs `cargo metadata`; set `false` outside Rust) |
| `repo` | `false` | One `repo` record for the checkout: README, LICENSE, `.github` files, CODEOWNERS rules |
| `workflows` | `[]` | Globs: `workflow` records for GitHub Actions workflows, and `action-ref` records for the actions they use |
| `betterer` | `[]` | Globs: one `betterer` record per test in each Betterer results file |
| `pageReview` | unset | Checkout-relative JSON file selecting the public task guides and evidence files for writing assessments. Applies to `site-page` records. |
| `skills`, `connectors`, `agentDocs`, `plugins`, `packages`, `schemas`, `examples`, `pages`, `assessments` | `[]` | Globs for Seikika's own standards (`skill`, `connector`, `agent-doc`, `plugin`, `package-json`, `json-schema`, `example`, `site-page`, `assessment` records) |
| `schemaSources` | `[crates/seikika-model/src/schema.rs]` | Paths relative to `root` supplied as evidence for whether an analyzer or compiler names a schema file |
| `siteDir` | `site` | Starlight project directory relative to `root`, used to find public connector and package guides |
| `assessmentManifest` | absent | Portal path relative to `root`. Validates assessment files and checks whether each one covers the current rubric and records its hash. |
| `standardPackages` | `[]` | Globs for Seikika package manifests, usually `packages/*/seikika-package.yaml` |
| `dependencies` | `false` | One `dependency` record per direct external Cargo dependency |
| `jsWorkspace` | `false` | One `js-workspace` record: pnpm or npm workspace, lockfile, `packageManager` pin |
| `expoApps`, `storybooks` | `[]` | Globs: `expo-app` and `storybook` records ([Expo](https://expo.dev/), [Storybook](https://storybook.js.org/)) |
| `portals` | `[]` | Globs, usually `*/.seikika/seikika.yaml`: one `portal` record per child portal found in a checkout |
| `git` | `[]` | `[{key, url, branch}]`, written by `federation.children`: each repository is cloned into `<root>/<key>`, kept at its branch, and read as one `portal` record |
| `githubOrg` | unset | `{organization, publicOnly?, workflows?, reports?}` switches to `federated-repo` records. Enable `workflows` for offline `zizmor` audits and `reports` to read published child snapshots. Optional flags default to `false` |
| `data` | `[]` | `[{kind, globs, paths?, hashPaths?}]`: entries of YAML or JSON files as records of `kind`, each with a string `id` |

### Nested settings

| Setting | Default or requirement | How to use it |
| --- | --- | --- |
| `git[].key`, `git[].url` | Required strings | Local child directory name and Git origin. |
| `git[].branch` | `main` | Branch to fetch into the child checkout. |
| `githubOrg.organization` | Required in this mode | Organization login. This mode reads GitHub in place of local collectors. |
| `githubOrg.publicOnly` | `false` | Limit inventory to public repositories. Private inventory requires authentication. |
| `githubOrg.workflows`, `githubOrg.reports` | `false` | Enable workflow audit records or read published child reports. |
| `githubOrg.token` | Existing GitHub credential | Token for organization discovery. Fallbacks are `GH_TOKEN`, `GITHUB_TOKEN` and the GitHub CLI. |
| `githubOrg.app.appId`, `githubOrg.app.privateKey` | Omitted | App ID string and PEM secret reference for installation authentication. Give the App Contents read access. |
| `githubOrg.app.installationId` | Discover by organization | String ID for a known installation. |
| `data[].kind`, `data[].globs` | Kind required, globs default to empty | Read matching YAML or JSON lists (or a `records` array). Each entry needs a string `id`. |
| `data[].paths`, `data[].hashPaths` | `[]` | Field names holding paths to check for existence or files to include in the record hash. |
| `data[].commands`, `data[].ci`, `data[].naming` | `[]` | Field names holding commands to resolve, paths to look for in CI, or documents expected to mention the entry’s name. |

## Read matching files

You need the Seikika CLI and `seikika-connector-workspace` from the same 0.2 source revision. Start in a checkout with a portal manifest and at least one Markdown file under `docs/`. [Install a connector](/start/install/#build-from-source) · [Repo portal quickstart](/start/quickstart/)

Add this entry to the `connectors` list in `seikika.yaml`. The `**` pattern includes nested directories. Set `crates: false` to read files without running Cargo metadata.

```yaml
connectors:
  - name: workspace
    package: builtin:workspace
    runtime: in-image
    config:
      root: .
      crates: false
      files: ["docs/**/*.md"]
    records: [file]
```

From the checkout root, read the records. If your manifest is in `.seikika/`, pass `--portal .seikika` in place of `--portal .`.

```bash
seikika connector records --portal . --name workspace
```

Look for a `file` record with an external ID such as `file:docs/setup.md`. Its data includes the path and line count. The connector can resync a full set of records and refresh by external ID.

## Choose other inputs

Set `docs` to Markdown file patterns for `doc` records with links and other document facts. Set `repo: true` to collect facts about the README, license, and repository settings. Leave Cargo metadata enabled to get a `crate` record per workspace member. The reference lists every option, including dependency, workflow, and public site records. [Workspace configuration and record reference](https://github.com/seikika/seikika/blob/main/docs/reference/workspace-connector.md)

Workspace reads the local tree for these checks. A parent portal can also fetch repositories configured for federation and read them as `portal` records. [Federate repository actions](/operators/federate-actions/)

Set `githubOrg` to score an organization from GitHub's default branches with a single parent scorecard. [Organization scorecards](/demo/organization/)

For a hosted scanner, set `githubOrg.app` with `appId` and a `privateKey` secret reference. Install the app on the repositories to scan with Contents read permission. The Workspace connector looks up the installation on `githubOrg.organization` before requesting a token. An explicit `installationId` overrides discovery. [GitHub App deployment example](https://github.com/seikika/seikika/tree/main/examples/cloudflare-containers#publish-a-public-catalog)

## Troubleshoot missing records

- If no files match, check your working directory, `root`, and any `exclude` patterns. Patterns are relative to `root`.
- If Cargo metadata fails on a checkout without a Cargo workspace, set `crates: false`. On a Rust project, check that Cargo is on the path and that `cargo metadata` runs in the checkout.
- If your report lacks entities, check that your manifest declares the emitted kinds and maps their fields. [Portal manifest reference](/operators/manifest/)

[Connector implementation](https://github.com/seikika/seikika/tree/main/crates/seikika-connector-workspace/src) · [Portal manifest](/operators/manifest/)
