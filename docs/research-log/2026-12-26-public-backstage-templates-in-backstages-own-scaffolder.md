---
date: 2026-12-26
---

# Public Backstage templates in Backstage's own scaffolder

More than half of 1,461 public software templates finish in today's Backstage with generated inputs: 815
succeed with at least one of two input sets. Seikika has no score yet. This entry records Backstage's side
of [backstage-templates](../../experiments/backstage-templates/README.md), whose README registers the
metric and gives the commands.

The corpus comes from 3,720 files that GitHub code search found. `corpus/corpus.tsv` lists the
repositories, commits, paths and hashes. A hash puts whole repositories in one of two halves. The runner
is developed on `dev`. Only counts were read for `held`.

| Status, by case | dev minimal | dev full | held minimal | held full |
|---|---:|---:|---:|---:|
| Succeeds (`ok`) | 381 | 405 | 381 | 390 |
| A step fails (`failed`) | 296 | 274 | 315 | 302 |
| Rejected before the run (`refused`) | 9 | 9 | 19 | 19 |
| A source is not available (`needs-source`) | 25 | 23 | 22 | 24 |
| No input satisfies the form (`inputs-failed`) | 9 | 9 | 4 | 6 |
| No result within the limits (`harness`) | 0 | 0 | 0 | 0 |
| All | 720 | 720 | 741 | 741 |

Templates that succeed with at least one input set: 413 in 269 repositories in `dev`, 402 in 263
repositories in `held`. Those are the ones that the metric counts.

## Why templates fail

In `dev`, 387 of the 570 failures are an input that the action does not declare. `allowedHosts`, passed to a
publishing action, is in 298 of them. Current action schemas come from zod and forbid undeclared inputs.
The GitHub module 0.7.1 had a plain JSON schema without that ban, and 0.8.0 is the first with zod, read
from the published packages. With `--unknown-inputs allow` the same corpus gives:

| Status, by case | dev minimal | dev full | held minimal | held full |
|---|---:|---:|---:|---:|
| Succeeds | 543 | 569 | 558 | 574 |
| A step fails | 131 | 107 | 138 | 118 |
| Rejected before the run | 9 | 9 | 19 | 19 |
| A source is not available | 28 | 26 | 22 | 24 |
| No input satisfies the form | 9 | 9 | 4 | 6 |
| No result within the limits | 0 | 0 | 0 | 0 |

Templates that succeed with at least one input set are then 571 in `dev` and 582 in `held`.

In the first table, 91 of the 570 `dev` failures follow an action that is not installed here, so the real
action might have prevented them. 26 of these also pass an undeclared input. Each result says so in its notes.

## How far to trust it

- Actions that reach outside are recorded, not run. Their outputs follow the module sources and were not
  compared with a real GitHub or GitLab.
- A repeat of all 2,922 cases gave identical results but for the leftover workspace of one failed `held`
  case. The comparison does not read the workspace of a failed case.
- Comparing the `dev` results with themselves gives a share of 1, and a changed file or input is reported.
  `node --test` covers both.
- Inside the sandbox, a probe could not write to `/tmp` or `/home` and could not open a connection.

Versions: `@backstage/plugin-scaffolder-backend` 4.3.2 with `nunjitsu` 0.7.0, Node 22.24.0. The engine's
lockfile has the rest. Backstage and Roadie packages are Apache-2.0 and nunjitsu is MIT. They are installed
for this local measurement and not redistributed. Templates belong to their authors, so none is committed.
