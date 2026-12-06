---
date: 2026-12-04
---

# Front-end lint fleet: ESLint, Oxlint and Biome hands-on, and a live GitLab mirror

For [frontend-lint-fleet.md](../design/frontend-lint-fleet.md). Toolchain pinned in
`examples/frontend-lint-fleet/tools/toolchain` (npm lockfile): ESLint 10.16.0, @eslint/js 10.0.1,
typescript-eslint 8.74.0, eslint-plugin-vue 10.13.0, globals 17.15.0, Oxlint 1.96.0, Biome 2.6.10;
Node 22.23.5 on Linux.

| Claim | How it was checked | Result |
|---|---|---|
| ESLint 10 no longer reads eslintrc | The central scan over `data/analytics` (`.eslintrc.json`, ESLint 8 range) | Fails with "ESLint couldn't find an eslint.config.* file."; recorded as `centralError`, the unit stays unmeasured |
| Bulk suppressions appear in JSON output, distinguishable from directives | `eslint --suppress-rule` in `web/checkout`, then `--format json` | `suppressedMessages[].suppressions[].kind` is `file` for bulk, `directive` for `eslint-disable` |
| Oxlint runs an ESLint plugin | `.oxlintrc.json` `jsPlugins: ["@acme/eslint-plugin"]` in `labs/edge-widgets` | The org rules report as `@acme(no-legacy-http)`; a clean run reports `number_of_files` |
| Biome writes GitLab Code Quality | `biome ci --reporter=gitlab --colors=off` | Code Quality JSON (without `--colors=off`, ANSI codes); `format` diagnostics at critical severity; `recommended` deprecation notice is a real finding |
| The org plugin's rules work | `RuleTester` in `platform/eslint-config/packages/eslint-plugin/test` | 3 rules pass, including the JSX and Vue template forms and the named-import fixer |
| Evidence is reproducible | `regen-evidence.mjs --check` from a fresh `npm ci` | Identical; 4 s including the install |
| The team loop | `team-loop.mjs` | 7 of 7: bronze, five failing rules, silver after the fixes, ratchet records it, a default deep import fails it |
| A live GitLab mirror sees what the replay sees | `acceptance-gitlab.py` on GitLab CE 19.6.1 with a shell runner | 15 projects seeded, 13 mirrored, 1 empty, 1 closed to the token, 6 artifacts, 21 units; every static and CI-measured fact and 19 levels equal the replay; mirror 4.7 s, run 34 s |

Two harness lessons: a `[skip ci]` commit creates a newer *skipped* pipeline, so waiting on the
latest pipeline never ends; and a project with its repository disabled still lists a default
branch, so the mirror reads `repository_access_level` to report it as an error, not empty.

Package and grader checks: `seikika test` on the package's three policy portals (10, 2 and 2
assertions) and the example (17); `skills-ref` (agentskills 0.1.1) accepts `raise-lint-level`;
the benchmark grader accepted only its positive control after a repair (the config-only shortcut
had passed at exactly 0.90). Not checked: how agents perform (the benchmark has not run), and
GitLab.com's own limits on artifact downloads.
