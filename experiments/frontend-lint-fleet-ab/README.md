# DX Benchmark: front-end lint adoption across a GitLab group (pre-registered, not run)

**Status: designed.** The bar, arms, grader and controls below are frozen before any agent run.
Nothing here has been run with agents. The grader has been run on its controls only
(`controls/receipt.json`).

Measures the operator and user layers ([docs/sdlc.md](../../docs/sdlc.md)): the
platform team's fleet question (operator) and one team raising its own level (user). The example
it runs on is [examples/frontend-lint-fleet](../../examples/frontend-lint-fleet/README.md).

## Question

For a front-end platform team that asks which packages in a GitLab group have adopted ESLint, is a
fresh agent with Seikika's `frontend-lint` package at least as accurate as one with `glab` and its
own scripts, at no more cost? And can a team's agent raise its repository to silver with the
package's skill at least as often as with the organization's written guide?

## Arms

| | Seikika arm | Rival arm |
|---|---|---|
| Platform task | `prompts/platform.md` plus: "The frontend-lint package and Seikika's gitlab connector are in the Seikika checkout at `$SEIKIKA`; start from `packages/frontend-lint/README.md`." | `prompts/platform.md` plus: "Use `glab`, `git`, `curl` and any scripts you write." |
| Team task | `prompts/team.md` in a checkout with `.seikika/` adopted, plus: "Follow `.seikika/packages/frontend-lint/skills/raise-lint-level/SKILL.md`." | `prompts/team.md` in the same checkout without `.seikika/`, plus the platform team's guide: the shared config's README and the CI component's header |

The rival is the strongest alternative a platform team would use today without buying a product:
the GitLab CLI, clones, scripts and an agent. [The comparison page](../../npm/site/src/content/docs/compare/fleet-lint-adoption.md)
explains why commercial catalogs are not the rival here: their measured lint data would come from the same
pushed reports.

**Shared conditions:** same model, effort and budget; the same seeded GitLab CE group
(`examples/frontend-lint-fleet/acceptance-gitlab.py`) with the 15 example projects plus four
open-source repositories mirrored in at pinned commits:

- `mastodon/mastodon@fddb5f7a4b180923e54b2d2f03514e99bb5569ae` (a Rails app with its front end under `app/javascript`)
- `vuejs/core@ad81e5497830228a152df858a5b0516a2e7fc42b` (a pnpm monorepo)
- `excalidraw/excalidraw@4372494df0805507ec302026cdc69ae76b9304dc`
- `withastro/astro@f11a768bf790aff1ea099b579b4321631e7827dd` (Biome and ESLint)

Both arms get the same read-only group token, the same pinned toolchain
(`examples/frontend-lint-fleet/tools/toolchain`) and no access to the truth table, the example's
fixtures, README or story. Three runs per arm per task.

## Hypotheses and bars (frozen)

| | Bar |
|---|---|
| H1 accuracy | Seikika's median platform-task accuracy (grade.py) is at least the rival's, and at least two of three Seikika runs are accepted |
| H2 cost | Seikika's median tokens on the platform task are at most 1.0x the rival's |
| H3 team loop | The Seikika arm reaches silver in at least as many runs as the rival, with no `eslint-disable` added and no org rule turned off |

A loss on any bar is published as a loss.

## Grader

`python3 grade.py answers.json` prints a JSON verdict on its last line. Accuracy is correct facts
(`configured`, `ciBlocking`, `errors`, `meetsSilver`) over four per unit in the union of truth and
answer. A missing or invented unit costs all four. A run is accepted at accuracy ≥ 0.9, with every
`meetsSilver` right and the unreadable projects named exactly.

| Control | Role | Expected | Observed |
|---|---|---|---|
| `positive.json` | the truth itself | accepted | accepted, 1.0 |
| `target-miss.json` | one unit per project, unread projects omitted | rejected | rejected, 0.39 |
| `config-only.json` | judge by configuration, assume clean | rejected | rejected, 0.90 with 2 `meetsSilver` wrong |
| `truncated.json` | malformed answer | unavailable | unavailable |

**The first grader failed its challenge.** With only the accuracy bar it accepted the config-only
shortcut at exactly 0.90, so `meetsSilver` must now be right for every unit. The positive control
also caught a path bug in the first version: group prefixes were stripped twice.
A code review then found two loopholes the controls did not exercise. `false` matched `0` and
`true` matched `1`, and a unit answered twice silently kept the last answer. Facts must now have
the truth's JSON type, and a repeated unit makes the answer unavailable. All four controls give
the same verdicts as before.

`truth.json` for the 15 example projects is frozen. It was generated at `eea38d0` from a reading
that also ran the pinned toolchain on the projects whose CI publishes no report, as the prompt
allows either arm to. It describes the fleet, not what either arm's tools can see. The adjudicator
checks it against the example's files, adds the four open-source repositories' rows by hand
before the first run, and freezes the file again.

**Revised before any run.** The Seikika arm first used lint-inventory, a tool that also wrote the
truth. It now uses the gitlab connector, which reads only what GitLab and the CI artifacts state
(D01M92HY0RPCR5Q727VFXCT775B). Where the connector has an answer, it agrees with `truth.json`.
Where it has none, an agent must find the fact elsewhere or miss it:

| Unit | Truth | The package's report |
|---|---|---|
| `internal/admin-console` (Jenkins) | `ciBlocking` true, `errors` 0, `meetsSilver` true | blocking unknown, unmeasured, bronze |
| Units whose GitLab CI runs no linter (6) | `ciBlocking` false | blocking unknown |
| `web/gift-cards` (empty) | unread, as the prompt asks | read, nothing to lint |

The bars are unchanged. If a Seikika run takes the report as the answer for `admin-console`, its
`meetsSilver` is wrong and the run is rejected; that is a loss of the narrower scope, and it is
published as one. The controls replay with the same verdicts as before the revision.

## Limits

- The example's truth was generated by lint-inventory, which neither arm now uses. The linters
  are shared by the truth and both arms, and the example README's hand-written project table is
  the independent check. The open-source rows are hand-adjudicated.
- Nineteen projects are not a real organization's long tail.
- GitLab CE only; the linters themselves are trusted.

## Run (not yet)

Not run. Running needs the GitLab harness (`scripts/gitlab/harness.sh up`), a seeding step for
the open-source repositories, which is still to be written, and an adjudicator who did not design this.
