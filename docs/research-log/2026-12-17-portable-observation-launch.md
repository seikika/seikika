---
date: 2026-12-17
---

# Portable observation launch

On Linux, the local report reader reused measurements with the same rule
results as live collection. These checks used the workspace CLI and Runner
on top of the [SQL rehearsal](https://github.com/seikika/seikika/pull/720),
Python 3.12, Ruff 0.14.0 and the pinned repository toolchains. They cover
one administrator and trusted inputs. They establish no cross-operator trust.

## Report and producer

- Ran both shell blocks in the [example](../../examples/portable-observations/README.md).
  The controller wrote two packets. The reader logged two reuses and reported
  both rules passing for `file:app.py`. The LCOV and SARIF fixtures have
  simulated times. All five smoke tests passed with an empty connector
  directory. All four connector registrations passed separately.
- Ran the [guide](../../npm/site/src/content/docs/operators/observations.md)
  commands in Bash with a temporary test portal, the profile's one-source
  request adapted for an unstamped NDJSON job, a local tree state and the
  controller's plan digest. Capture, replay and live comparison all passed
  the same rule. The comparison logged an independent live execution.
- Ran `mise run test:evidence-contract`. All 60 Node and six Python tests
  passed. The real Runner started Ruff ten times for ten ordinary reports,
  once for ten cooperating captures and zero times for ten pinned reads.
  Scores and results matched across all 30 evaluations. The capture batch
  ran concurrently. These counts cannot predict elapsed savings for a team.
- The PostgreSQL 16.16 and SQLite [recovery checks](../../experiments/evidence-contract/operation.py)
  passed with the verified 0.12.1 release as the middle portal. It read a
  published report, never the new packet format. Preserve the authorized
  revision and grant independently when restoring a database.

## Release and rollback checks

- The Runner's ten unit tests and three process tests passed. The scoped
  refresh control delivered the requested record on success and discarded
  it after a nonzero exit from the same producer.
- The new documentation inventory test failed before the capability was
  registered. All six inventory tests passed after the fix. The writing
  checks rated both affected site pages gold.
- The release recovery suite passed three tests. In an isolated copy the
  inventory assertions caught removal of the file comparison, a count-only
  comparison, acceptance of missing files and acceptance of extra files.
- Validated both operator manifests against the vendored Agent Plugins
  1.0.0 schemas and all 68 plugin skills with skills-ref 0.1.1. Two blind
  calibration runs qualified the agent profile for the report skill review.
- Ran `mise run rehearse:evidence` with disposable inputs. In Chromium at
  1280, 390 and 320 pixels, checked all 14 scenarios, previous and next
  events, first and last controls, the three Ruff counts and horizontal
  overflow. All checks passed without a page error.
- A directory scan excluded a file with a known finding and still exited
  successfully. The regression test failed before the explicit-file guard.
  With the guard in place, portable capture refused directory and forced
  exclusion jobs. Explicit isolated scans kept the 10, 1 and 0 launch counts.
- All 14 CLI observation tests passed, including the retained connector
  definition with the original timestamp default. The two additional
  recovery assertions each caught removal of the corresponding digest check
  when the other check still passed.
