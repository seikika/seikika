---
id: D01M96TKCBNA3SX4678JFVTJXWF
decided: 2026-12-06T23:30:00Z
---

# Pull requests run only the CI jobs their changes can affect; main runs every job

## Decision Outcome

**On a pull request, `ci.yml`'s `changes` job runs `scripts/ci-changes.py`, which selects the
gated jobs whose input files changed. The jobs that score or test the whole repository (`rust`,
`rust-rehearsals`, `rust-self-portal`, `rust-workspace`) run on every change. Every job runs on
main. `merge-readiness` accepts a gated job that was skipped as unaffected, but only when `changes`
succeeded.** The Release workflow no longer runs on pull requests (`pr-run-mode = "skip"`), and
CodeQL cancels a pull request's superseded analysis, as `ci.yml`, `mise.yml` and `pages.yml` already do.

1. **CI capacity was the bottleneck of the development loop.** A pull request started 33 jobs, about
   76 runner-minutes. With six pull requests open, each had 9 to 24 jobs waiting at once, and the
   median wait for a runner was 2 to 6 minutes per job. The `merge-readiness` gate itself waited for a
   runner after every test had passed.
2. **A job's inputs are the files it reads, followed where the repository already says them.**
   `ci-changes.py` lists each gated job's paths. It follows crate path dependencies, the packages an
   example portal includes, the local actions a job uses, and the mise tasks a job runs. A change to
   one job's block in `ci.yml`, or to one task in `mise.toml`, selects only the jobs that use it. A
   change to anything they share, or to the selector, selects every job.
3. **A wrong skip is caught on main, not hidden.** Main runs every job for each commit, which the
   publishers need anyway. A skip that should have run turns main red at the merge that caused it.
   `scripts/test_ci_changes.py` checks that every job in `ci.yml` is gated, always run or a control
   job, and wired to `changes`.
4. **Measured over the last 150 merges to main,** the selector would have skipped on average 8.7 of
   the 15 gated job slots per pull request, about 11.4 runner-minutes. It skips none of them for a
   change to a widely used crate. The Release workflow's one planning job is a further job slot
   per pull request: the mise smoke workflow already runs `dist plan` on every pull request.

## Pros and Cons of the Options

Rejected:
- **Path filters on whole workflows.** A filtered workflow reports nothing, so it can neither be
  required nor counted by `merge-readiness`. A job-level `if:` reports `skipped`, which the gate reads.
- **A third-party paths-filter action.** It needs another pinned dependency, and it cannot follow
  crate dependencies, package includes or the mise tasks a job runs.
- **Gating CodeQL by path.** The ruleset's code scanning rule expects an analysis for each pull
  request, so CodeQL still runs on every one and only stops early when superseded.
- **Skipping the whole-repository jobs.** They score the Seikika-for-Seikika portal, which reads
  docs, packages and workflows as well as code, so no path is outside them.

## More Information

Sources: [maintainer-sdlc.md §4](../design/maintainer-sdlc.md#merge-checks) ·
[research log](../research-log/2026-12-06-path-aware-ci-jobs.md)
