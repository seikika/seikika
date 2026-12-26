---
date: 2026-12-26
---

# Faults that sessions found in the local CI command

Three sessions used `scripts/ci-local.py` within hours of its merge into the effort branch and reported
where it misled them. Two faults failed correct code. One passed a test that had checked nothing.

| Fault | What a session saw | Now |
|---|---|---|
| The archive check compiled one commit's crate against another's | "no method named `save_outcome`" in correct code. Cargo unpacks the packaged crates as registry crates, and it keeps such a crate while its version is the same | Each round forgets those copies and what was built from them |
| The UI build emptied `ui-dist` while another job compiled it | "couldn't read `ui-dist/assets.rs`" | The build is finished in `npm/ui/dist` and then moved. The same content is left alone, so Cargo does not build the crates again either |
| `start --failed` kept the last commit's builds | A fixed story failed again after 8 minutes, because the old Storybook was probed | A new commit runs the build steps before each failed step first |
| Two tests return early for root | `a_same_user_process_cannot_read_the_server_environment` counted as passed, and nothing said that it had not run | The round runs both as `nobody`. A test fails when another one starts to skip for root without being listed |
| zstd could not be installed in a new container | "Unable to locate package zstd" | The package lists are updated first |
| The report-states check has a limit of 300 seconds, and local jobs share a machine | A timeout beside another job, and under 4 minutes alone | A local round allows 900 seconds. GitHub's limit is unchanged |

Four other messages cost time:

- `check-generated.sh` ran for minutes without the pinned tools and then named files that were correct.
  It now asks `seikika doctor` first and stops in about a second.
- The server test hid the server's log and waited 30 seconds for a server that had already ended.
- "action runs: Permission denied" named neither the directory nor `SEIKIKA_STATE_DIR`.
- `security-smoke.py` without an argument ended in an `IndexError`.

`mise run check` now includes the UI scripts' unit tests, which take seconds. A pull request had been
pushed with one of them failing.

## What was checked

A local round tested commit 083630df merged into 8506d765 with two lanes: 155 steps passed, 1 failed
and 2 needed Docker.

- The archive check passed in a checkout that still held copies from an earlier round.
- The UI and acceptance jobs ran side by side, and M2 acceptance passed.
- Both tests that skip for root passed as `nobody`.
- The report-states evidence took 334 seconds, which the old limit would have stopped.
- The failure was the self-portal pages check, which the effort branch had already corrected in 762276a7.

A second `pnpm build` with the same sources left every embedded file untouched. That includes the
source record that #923 added on main, which the build used to rewrite each time.
