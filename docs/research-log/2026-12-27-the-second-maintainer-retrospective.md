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
| `check-generated.sh --write` recorded a crate's failing tests in the ratchet baseline and printed only "wrote" | A real failure nearly entered the baseline. `--update` cannot tell that a failure is new when the earlier outcome was unknown | It refuses such a change, prints the command that records it on purpose, and names every other change of a known entity |
| A round filled the disk after 43 minutes, and `start --failed` refused to go on | About 20 minutes to choose the remaining jobs by hand | `start --failed` also runs what never ran. A round asks for 32 GB at the start, because its build took 29 GB |

The release build that round one's reports asked for was already on main (#944).

## What was checked

A round of every job (`start --all`) on `d7765a76`, merged into the effort branch at `ec09bfa1`: 184 steps
passed, 10 failed and 3 could not run in a cloud session. The ten had four causes. A test still expected
the old message of `check:writing`, the corrected story had an unused variable, the ratchet baseline lacked
the new task, and the docs site could not install the released CLI. `ci-local.py` now fetches that CLI from
the GitHub release and checks its digest.

`start --failed` then ran on `4b7d4017`, merged into the effort branch at `09acf0ff`: 18 steps passed and
none failed, among them the whole docs site job. The other steps did not run again on that newer base.
`check-generated.sh` and `ci-local.py --failed` changed after the first round, and their own tests cover them:
84 in the shell suite and 30 in `scripts/test_ci_local.py`.

The full story probe ran once: 260 stories in four views, with 1,036 passes and 4 failures, all four in the
story described above. That story passes since it was corrected.
