---
id: D01MAZK36GAHJ0DWJ3SCNVX4NP3
decided: 2026-12-29T00:25:44Z
---

# Merge into main through a merge queue

## Context and Problem Statement

The ruleset of main requires a branch that is up to date, so each merge to main makes every other
open pull request run its checks again. On 2026-12-27 pull request #833 lost three rounds, of 56, 71
and 65 minutes, because three others landed first. Logan owns the rules of main and chose the queue.

## Considered Options

- **A merge queue.** GitHub tests the commit that will become main, in order.
- **No up to date rule.** Two pull requests that pass alone could break main together, as in
  [incident #513](https://github.com/seikika/seikika/issues/513).
- **Keep the results of jobs whose inputs did not change.** The jobs that always run would still
  repeat, and a merge that changes code would repeat nearly everything.
- **Keep the rule.** A long pull request loses a round each time another one lands.

## Decision Outcome

Main has a merge queue. A pull request still passes `merge-readiness` on its own first. The queue
then runs `ci.yml` for the commit it is about to put on main, and merges it when
`merge-readiness` passes. One pull request reaches main at a time, because the publishers read each
push to main as one approved merge. The [maintainer SDLC](../design/maintainer-sdlc.md#merge-checks)
lists the settings.

This replaces the part of [D01M8BGV74Y3HZ8FGVER94F2JXG](D01M8BGV74Y3HZ8FGVER94F2JXG.md) that updates a
branch when its base changes. A conflict with main still needs an update.

## Consequences

- A pull request does not start over when another one lands.
- Each merge costs one more run of the selected jobs, and main then runs every job as before.
- GitHub does not apply code scanning merge protection to the queue's own commits. It applies it to
  the pull request.

## Confirmation

`scripts/test_ci_changes.py` fails when `ci.yml` does not run for the queue, or when one of its steps
compares with the base of a pull request only. Reopen this when the queue is slower than the restarts it
prevents.
