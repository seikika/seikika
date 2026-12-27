# Checkout measurements

A package selects its command, arguments, record kinds and standards. Each command
works from a checkout without a portal. For example, the [pnpm and Expo
package](../../packages/pnpm-expo/README.md) runs the following command when its
`apps` parameter selects one project.

```sh
node packages/pnpm-expo/measure.mjs --apps 'apps/mobile/app.json'
```

## Choose a tool

Install `seikika-facts` on `PATH` for reusable file selection and parsing.
The package scripts use Node.js 22 or later. Run them from the repository
being measured, adjusting the script path to the installed package.

| Command | Records | Configuration |
| --- | --- | --- |
| `seikika-facts files` | repo, doc, file, document | repo, docs, files, documents, counts, captures, capturePrefixes |
| `seikika-facts data` | configured kinds | data |
| `seikika-facts cargo` | crate, dependency | crates, dependencies |
| `seikika-facts npm` | package-json | packages |
| `node packages/github-actions/measure.mjs` | workflow, action-ref | workflows |
| `node packages/pnpm-expo/measure.mjs` | js-workspace, expo-app | --apps GLOB |
| `node packages/storybook/measure.mjs` | storybook | storybooks |

Betterer remains available to older declarations through the compatibility adapter.
For commands other than Expo, pass `--json` and one JSON object. For example, run
`seikika-facts files --json '{"docs":["*.md"],"lastChange":false}'`.
The runner appends the value of `jsonArg` as one serialized argument.
Set `localOnly: true` to require evidence from this checkout and exclude
the source from independent input datasets. A job
publishes its declared kinds and closes each requested snapshot, including
empty ones. A failed command fails the collection.

```yaml
connectors:
  - name: sources
    package: builtin:runner
    runtime: in-image
    config:
      localOnly: true
      jobs:
        - name: debug-statements
          command: [seikika-facts, files, --json]
          parse: ndjson
          kinds: [file]
          jsonArg:
            files: ["web/src/**/*.ts"]
            exclude: ["**/tests/**"]
            counts: {debug: '\bconsole\.log\('}
    records: [file]
```

## Upgrading

Install the matching CLI, runner and `seikika-facts`. The release installer
places them together. A source build uses `cargo build --locked --workspace`.
Keep a source's name, record kinds and external IDs when existing observations
must remain addressable. Older in-image `builtin:workspace` declarations and
`inspect: true` configs expand to fixed commands and reject user-defined jobs.
For old command pipelines `seikika-connector-runner --inspect` still accepts
a JSON object on stdin. Version 0.16 and earlier require the original connector.

Upgrading the packages themselves changes provenance. The inventory sources are
`pnpm-expo`, `storybook` and `workflow-inventory`. Move the old globs to
`apps`, `configs` and `workflows` respectively and remove duplicate inventory
requests. Keep old package pins if stored observations must keep their original
source. Test a resync before switching a hosted portal.

## Legacy configuration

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
| `documents` | `[]` | Globs: one `document` record per Markdown match, with the page's text, for a kind's [`documents` rule](../design/documents.md). Read by `seikika-facts files` only |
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
[mod.rs](../../crates/seikika-connector-runner/src/legacy.rs)).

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
| `document` | `path`, `directory`, `folder` (the directory's own name), `format`, `content` |
| `repo` | README, LICENSE, CODEOWNERS and `.github` facts ([repo-portals.md](../design/repo-portals.md)) |
| `workflow`, `action-ref` | Triggers, permissions, timeouts, `uses:` and how each is pinned ([github-actions-standards.md](../design/github-actions-standards.md)) |
| Others | Described in the design docs that use them (`seikika describe portal .seikika` lists a portal's kinds and fields) |

`lines` counts lines as `wc -l` would, plus a last line without a newline. `matchLines` is 1-based.

## Checking a configuration

```bash
seikika connector test --name workspace --portal .seikika -- seikika-connector-runner   # the protocol
seikika report .seikika -o failures                   # what the portal's rules make of the records
```

## Sources

- [crates/seikika-connector-runner/src/legacy.rs](../../crates/seikika-connector-runner/src/legacy.rs): configuration and record routing
- [docs/design/workspace-debundling.md](../design/workspace-debundling.md): which records moved to which connector, and why
- [docs/design/seikika-for-seikika.md](../design/seikika-for-seikika.md) §3: why the connector reads files statically
