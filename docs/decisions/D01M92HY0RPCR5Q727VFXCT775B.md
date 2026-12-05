---
id: D01M92HY0RPCR5Q727VFXCT775B
decided: 2026-12-05T07:33:22Z
---

# Front-end lint facts come from the tools that own them; no lint-inventory

**The `frontend-lint` package reads each fact from the tool that owns it, through connectors a
portal already runs. The `lint-inventory` npm CLI is removed.** Seikika gains the general parts
in Rust, where any standard can reuse them:

| Fact | Owner | How Seikika reads it |
|---|---|---|
| Packages and dependencies | `package.json` | workspace connector `package-json` records; gitlab connector `repository` (tree and raw files) |
| Setup files and what they mention | the files themselves | `file` records with `counts` regexes, from either connector |
| A lint result | ESLint JSON, GitLab Code Quality (Biome, Oxlint), SARIF | runner `parse`, or the gitlab connector reading the job's artifact; both roll the findings up to `package.json` directories (`units`) |
| Rules switched on | the linter's `--print-config` | runner `per: unit` job, or a `{unit}` artifact path |
| Whether CI blocks, and for which commit | GitLab's pipeline and jobs API | gitlab connector: `allow_failure`, status, the pipeline's `sha` |

The roll-up (`seikika_connect::lint::roll_up`) and the enclosing-package list (`unitAndBelow`)
live in the connector SDK, so the workspace, runner and gitlab connectors attribute files to
packages the same way. The ratchet also keeps an unknown the baseline already recorded, so a rule
a portal has no source for (whether CI blocks, scored from a checkout) does not block
`--update`.

**Why.** lint-inventory was a new CLI that every operator had to install, written in untyped
JavaScript, and it re-derived facts its sources already state. It parsed config files and CI
YAML statically, so it broke when the ecosystem changed formats. It covered GitLab, GitHub,
Jenkins and three linters at once, which made it hard to prove correct. Reading each tool's own
output keeps the facts as correct as the tool. The tests then pin that output: fixtures from real
linter runs, and the gitlab connector's records through a fake GitLab API.

**Narrower scope, accepted.** What the sources do not state is unknown, not guessed:

- `blocks-ci` for CI outside GitLab (Jenkins), and in a checkout;
- `org-rules` when no job keeps a printed configuration;
- CI path filters: the latest default-branch job is read as it is;
- there is no central scan with a pinned toolchain; a project's result is its own CI's.

| Alternative | Why not |
|---|---|
| Port lint-inventory to TypeScript | Still a new CLI to install, and still a static re-derivation of config and CI files |
| Port it to Rust as a new binary | The same scope in a new language; the problem is the scope, not the language |
| Parse ESLint configs in the workspace connector | A config is a program; only ESLint's `--print-config` knows its result |

Amends the reason in [D01M9100RE1QDDNE6ADBP92W5PS](D01M9100RE1QDDNE6ADBP92W5PS.md): the fixture
repositories are inputs the gitlab connector reads, and their exclusion from yamark stands. The
design is [frontend-lint-fleet.md](../design/frontend-lint-fleet.md).
