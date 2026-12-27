---
date: 2026-12-27
---

# The second maintainer retrospective: the fixes held, and checks that passed too easily

This round compared GitHub Actions with the [first round](2026-12-26-first-maintainer-retrospective.md),
read the recent commands of three sessions and worked through what eight reports had listed since then.

## Did the last round's fixes hold?

`scripts/retro.py --days 1`, read at 05:50 UTC. The window still holds some hours from before the fixes.

| Measure | 26 December | 27 December |
|---|---|---|
| Workflow runs that ended | 866 | 949 |
| Failed runs | 78 | 51 |
| Failed jobs | 218, taking 1,670 runner minutes | 91, taking 505 |
| Failed jobs whose log shows an exhausted API quota | 149 | 13 |

Sessions now run `scripts/ci-local.py` before a push, and none of the three read had its own copy of
ci.yml. They still worked around its tool setup: two of them put `/usr/local/bin` first on `PATH` in
most commands, and two filtered its output for the lines that mattered.

## What was fixed

| Pattern | Cost | Now |
|---|---|---|
| The story probe passed a story whose own interaction failed. It read the script errors before the interaction had ended | One of 260 stories had been failing unseen | The probe waits for the story to finish and names the failure. The story had drifted from the page and is corrected |
| `ci-local.py` read ci.yml only, but the `build` job of pages.yml runs on every pull request too | A push failed after 177 local steps had passed | A round runs that job last, as `pages`. Only the scan of the organization's public repositories stays with GitHub |
| A round passed, and main moved before the push | A push failed on a merge that nobody had tested | `wait` says that the base moved, and which jobs read what changed. `ready` asks the same just before a push |
| `exec` refused every command when one pinned tool was missing, and pip left no `ruff` where a system package had one | A few minutes for each of three sessions, and the `PATH` line broke the YAML check | The tools get their own copies. When one is missing, `exec` names it and runs the command |
| Missing connectors and prerequisites were named one a run | About a minute a run | All are named at once, with the `--skip` list |
| `mise run check` stopped at the first failed task | Three rounds to see two faults | It runs all of them |
| `check:yaml` counted unformatted files without naming them, and `check:writing` took one path | A `--write` and a diff to find two files, and a loop for ten pages | Files are named. `check:writing` takes several paths and names those that no profile covers |

The release build that round one's reports asked for was already on main (#944).

## What was checked

