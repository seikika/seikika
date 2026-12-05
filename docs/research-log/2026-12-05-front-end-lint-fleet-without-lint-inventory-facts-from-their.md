---
date: 2026-12-05
---

# Front-end lint fleet without lint-inventory: facts from their owners

For [frontend-lint-fleet.md](../design/frontend-lint-fleet.md) and D01M92HY0RPCR5Q727VFXCT775B. The same
pinned toolchain as the [2026-12-04 entry](2026-12-04-front-end-lint-fleet-eslint-oxlint-and-biome-hands-on-and-a.md); Node 22.23.5 on Linux; GitLab CE 19.6.1 with a shell
runner (`scripts/gitlab/harness.sh`); Seikika 0.5.0 from this branch.

| Claim | How it was checked | Result |
|---|---|---|
| The gitlab connector reads a real group as the fake API serves it | `acceptance-gitlab.py`: both fleets seeded from `.fleet.json`, jobs replaying the committed artifacts and failing as the fixtures' jobs did; read with a `read_api` group token at Reporter level; records compared field by field after mapping ids, shas and host | 26 projects; all 132 records (80 and 52) and 58 scores equal the committed fixtures and the replay. Seeding took 24 s and 15 s |
| The first live comparison finds what the fake API hid | The same script, before the fixes | 32 differences: Auto DevOps ran pipelines in projects with no CI file; a closed repository read as empty (a false pass); an empty project's `default_branch` is `main`, not null |
| GitLab hides a closed repository's default branch | `GET /groups/:id/projects` with group tokens at Reporter (20) and Developer (30) | `default_branch` absent and `empty_repo: false` at both levels; an empty project has `default_branch: main` and `empty_repo: true`. This corrects the 2026-12-04 note, which said a closed repository still lists one |
| A `[skip ci]` pipeline is listed as finished | `GET /projects/:id/pipelines?scope=finished` after a `[skip ci]` commit | Listed first, status `skipped`; the connector now reads the first one that is not skipped |
| ESLint 10 needs the file to exist for `--print-config`? | `npx --no eslint --print-config index.js` in `web/checkout`, which has no `index.js` | No: npx read `--print-config` as an npm option and ran a plain lint. `npx --no -- eslint --print-config index.js` prints the configuration for a missing file |
| The team loop on the workspace and runner connectors | `team-loop.mts` | 8 of 8: bronze, `blocks-ci` unknown and `org-rules` read from the team's `--print-config`, silver after the fixes, the ratchet records it and fails a regression; about 5 s after the 3 s evidence check |
| `--update` keeps an unknown the baseline recorded | `cargo test -p seikika-cli --test ratchet` (`update_keeps_an_unknown_the_baseline_recorded`) | Passes; before the change the team loop's second `--update` exited 1 |
| The package page's example runs as written | Its YAML in a copy of `packages/frontend-lint/tests/local/repo`, with the package path local | Validates; `apps/web` bronze, `packages/ui` gold; baseline created and checked. The first try failed: the snippet lacked `runtime` |
| The connector still matches GitLab after the review's fixes (G27) | `acceptance-gitlab.py` for both fleets, after the fixes and the monorepo's two new suppression files | Example 80 of 80 records and 36 levels; package 54 of 54 records and 22 levels |

Not checked: GitLab.com's limits on artifact downloads, and a group larger than the 26 projects.
