# Changesets (portable)

This directory holds **Changesets-compatible** release-intent files for Seikika.
The format matches [Changesets](https://changesets.dev/) (YAML frontmatter + summary),
but versions are applied by `scripts/apply-changesets.py`, not `@changesets/cli`.

cargo-dist (`.github/workflows/release.yml`) remains the binary publisher. Do not replace it.

## When to add a changeset

**Soft guidance:** any PR that changes a releasable artifact should add a file here.
CI does not fail PRs that omit one (Phase 1). Maintainers can add changesets on the
Version Packages PR if needed.

Releasable paths include:

- Rust crates / connectors (`crates/`, root `Cargo.toml`)
- Public npm packages in the release registry (currently `@seikika/ui` and `@seikika/astro-report`)
- Seikika packages (`packages/*/`)
- `actions/*/`
- Root changelog-worthy behaviour consumers depend on

## File format

```markdown
---
"seikika": minor
"@seikika/astro-report": patch
"actions/report": minor
---

Short summary for consumers — becomes a changelog bullet.
```

### How names map

| Frontmatter name | How it is resolved | Version source |
|---|---|---|
| `seikika` | Explicit in `config.json` → `registry` | `Cargo.toml` `[workspace.package].version` |
| `<package>` (e.g. `pnpm-expo`, `file-size`) | Discovered by `includes` glob `packages/*/seikika-package.yaml`; name = YAML `name:` | that package's `seikika-package.yaml` `version:` |
| `actions/<dir>` (e.g. `actions/report`) | Discovered by `includes` glob `actions/*/action.yml` | same git tag as `seikika` (lockstep; no separate Action semver file yet) |
| `@seikika/ui`, `@seikika/astro-report` | Configured `npm` includes read the `name` in each public `package.json` | Each manifest has its own version and adjacent changelog |
| `seikika-operator` | Explicit `registry` entry | Phase 3 plugin versioning |

New packages under `packages/<name>/seikika-package.yaml` and new Actions under
`actions/<name>/action.yml` are picked up automatically — you do **not** need to edit
`config.json` for each one. List only special cases (Cargo workspace, plugins) under
`registry`.

**Fixtures:** keep test packages under `pkg-fixture/` (or outside `packages/`), never as
`packages/**/seikika-package.yaml`, so Seikika-for-Seikika discovery and the ratchet stay
clean.

Inspect the resolved set:

```bash
python3 scripts/apply-changesets.py --list-registry
```

## Lockstep policy (default)

One release version ships binaries, in-repo packages, and Actions.
Package YAML `version:` **must match** the git tag (`vX.Y.Z` ↔ `X.Y.Z`).
The applicator sets every discovered package YAML to that version when applying.

For the mixed example above, Cargo, package YAML and the Action tag take the
minor bump. The Astro integration takes a patch from its own current version.
Multiple changesets for one package use its highest requested bump. An npm-only
changeset can ship independently. Name the public package whose consumers need the
change. The first summary line appears in each affected changelog.

Use stable `major`, `minor` or `patch` entries. See the [release planner and
dependency rules](../docs/RELEASING.md#npm-release-planning) for internal ranges,
supported lockfiles, private apps and differences from upstream Changesets.

## Workflow

1. Contributors merge feature PRs **with** `.changeset/*.md` files (versions on `main` stay unchanged).
2. On `main`, `.github/workflows/version-packages.yml` opens or updates a **Version Packages** PR that runs `scripts/apply-changesets.py`.
3. Keep the PR open to collect more changes. Merge it when the versions and changelog are ready to release.
4. After green CI on the merged SHA, the protected publishers release the changed npm packages and/or crates.
   A portable release also runs the image rehearsal and registry smoke, tags the merge and builds the binaries and image.
   See [Releasing Seikika](../docs/RELEASING.md) for setup and retry instructions.

Local apply (dry-run first):

```bash
python3 scripts/apply-changesets.py --dry-run
python3 scripts/apply-changesets.py
```

Self-test (also run in CI):

```bash
python3 scripts/test-apply-changesets.py
```
