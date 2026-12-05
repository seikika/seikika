# GitHub Fleet Runs: an Orchestrator, Workers, and a Results Branch Seikika Reads

*Status: very early and experimental (D01M8Z37KA82CGE1RAC8NGHHBXZ, proposed), with a
fixture-backed example in [examples/github-fleet](../../examples/github-fleet/README.md). Deferred:
the Seikika core and the actions framework come first, and this is not a downstream example to
build on until they are solid. This document is about the box:
carrying a tool's results from many repositories to one portal, and remembering them. The tools
are unchanged. zizmor in the example runs exactly as it does alone, and any tool with SARIF or
NDJSON output fits the same slot.*

## 1. Conclusion

An operator can already score an organization from one repository through the GitHub API
([github-org-federation](../../examples/github-org-federation/README.md)). What the API can't do is
run a tool on a checkout. GitHub Agentic Workflows (gh-aw) recommends a shape for that: a central
repository whose orchestrator picks target repositories and dispatches workers, each of which
checks out one target and runs a tool. This design makes that shape a Seikika source.

| Question | Answer | Evidence |
|---|---|---|
| What should Seikika standardize? | **The result, not the orchestrator.** One JSON file per repository and tool, `fleet-result/v1`, at `<repo>/<tool>.json` on a results branch, beside the tool's SARIF. Any driver that writes it is a source: a gh-aw orchestrator, a plain Actions matrix, a GitLab pipeline, or a laptop. | [`fleet-result.schema.json`](../../examples/github-fleet/fleet-result.schema.json); the example's five fixture results and one real result validate against it |
| Which parts should be gh-aw? | **The orchestrator, and any worker that needs an agent.** A worker that only scans should be a plain Actions workflow, which the orchestrator's `dispatch-workflow` can start. gh-aw runs one agent job per engine across all of a repository's workflows, and a gh-aw worker's steps run inside that job, so by default gh-aw workers scan one repository at a time. | gh-aw `reference/concurrency.md`, `reference/safe-outputs.md`; `seikika-fleet-scan.yml` passes actionlint and zizmor's auditor persona |
| Where should results persist? | **A results branch in the central repository.** The plain worker commits its own directory with an App token, and a gh-aw worker can use `repo-memory` with `target-repo`. Each worker writes only its own files, so concurrent pushes don't conflict, and git keeps the history. | gh-aw `reference/repo-memory.md` (§3) |
| What about custom properties? | **A projection, not the store.** gh-aw's compiler rejects `repository-custom-properties: write`, and a property holds one short value with no history or evidence. The portal can write a level back to a property for GitHub's repository filters and rulesets (§5.6). | gh-aw `reference/frontmatter-full.md`; [source-of-truth.md](./source-of-truth.md) `writeBack` |
| Can Seikika read it today? | **Yes, from a checkout of the branch**, with no new code. `builtin:git-files` in local mode reads `<root>/<repo>/<tool>.json` as one record per repository, and the inventory from `githubOrg` gives the commit each result must match. | `seikika test examples/github-fleet`: 6 of 6 pass. A real zizmor run on this repository, written by the worker's own step, was read and scored (§6) |
| Who picks the targets? | **Seikika.** The repositories with no result, a failed run, or a result for an older commit are rule failures, and `seikika report -o failures` lists them. The orchestrator dispatches that list, so choosing needs no model. | The orchestrator sketch; gh-aw's DeterministicOps pattern |
| Where do agents fit? | **Outside the score.** A worker runs the tool in deterministic `steps:` and ends with a `noop`, so no model starts and no tokens are spent. An agent is worth its cost for judgement: writing an assessment, or proposing a fix in a separate workflow. | gh-aw `reference/cost-management.md`, `reference/steps-jobs.md` |

The rest of this document is what gh-aw provides, how the options for storing results compare,
the design, what the example proves, and what to build.

## 2. The shape

```mermaid
flowchart LR
  subgraph central["acme/seikika-fleet (central repository)"]
    portal["portal/ (Seikika manifest)"]
    orch["orchestrator: gh-aw, daily"]
    worker["worker: plain Actions, one run per target"]
    branch[("memory/seikika-fleet")]
  end
  orch -- "seikika report -o failures" --> portal
  orch -- "dispatch-workflow, at most 20" --> worker
  worker -- "checkout, App token, contents: read" --> targets["target repositories"]
  worker -- "commit its own directory" --> branch
  portal -- "reads results" --> branch
  portal -- "githubOrg inventory: repos and default-branch commits" --> api["GitHub API"]
```

1. **The inventory.** The portal's `githubOrg` connector lists every repository and the
   default-branch commit it pins for each.
2. **The work list.** Each tool has a scorecard, and its bronze rules fail on a missing result, a
   failed run or a mismatched repository. Its silver rules fail when the scanned commit isn't the
   inventory's commit. The orchestrator turns those failures into a list of at most N
   repositories.
3. **The workers.** Each worker checks out one target at its default branch, runs the pinned tool,
   and commits `<repo>/<tool>.json` and `<repo>/<tool>.sarif` to the results branch. `<repo>` is the
   repository's name in lowercase, as the inventory lowercases identities.
4. **The read.** The portal reads the branch, joins each result to its repository, and scores it.
   A repository with no result fails coverage instead of disappearing.

## 3. What gh-aw provides, and its limits

All from gh-aw's documentation at commit `2031e79c` (3 December 2026), read from its repository.

| Need | gh-aw | Limits and cautions |
|---|---|---|
| A central repository with an optional orchestrator | CentralRepoOps: "A central automation repository holds the workflows, schedules, and credentials"; "Add an orchestrator when work needs shared prioritization, target selection, or phased rollout" (`patterns/central-repo-ops.md`) | Marked "Advanced". The docs' example orchestrator lets an agent choose the targets |
| Spawning workers | `safe-outputs.dispatch-workflow` with `max`; the worker takes `target_repo` as a `workflow_dispatch` input. The target may be a gh-aw workflow or a plain one: the compiler checks for "`.md`, `.lock.yml`, or `.yml`" | At most 50 per run, dispatched 5 s apart. The reference contradicts itself on the default `max` (1 or 3) and on cross-repository dispatch, so keep the orchestrator and workers in one repository (`reference/safe-outputs.md`, `reference/rate-limiting-controls.md`) |
| Workers running side by side | A gh-aw workflow's runs share a generated group with `queue: max`, and "only one agent job runs per engine across all workflows" (`gh-aw-{engine-id}`). Both can be overridden: `concurrency.group` and `engine.concurrency.group` | `job-discriminator` "has no effect on workflows triggered by `workflow_dispatch`-only". A gh-aw worker's steps run inside the agent job, so without both overrides its runs queue one at a time and also hold up the repository's other agentic workflows (`reference/concurrency.md`). A plain `.yml` worker has none of this |
| Checking out a target as an App | `checkout: {repository, current: true, github-app: {client-id, private-key, owner, repositories}}` | The agent never receives git credentials. Checkout and write credentials are set separately (`reference/checkout.md`, `reference/auth.mdx`) |
| Persisting results | `tools.repo-memory` with `target-repo`, `branch-name`, `file-glob`, size limits, `github-app`, and `validation.json-schemas` | Pushes aren't serialized, but a push rebases and retries up to 11 times, and `.jsonl` files merge as a union. "Have each run write its own file". The schema validator accepts a small subset: no `const`, `pattern`, `format` or bounds. In the workflow schema, `allowed-extensions` defaults to `.json`, `.jsonl`, `.txt`, `.md` and `.csv`, so `.sarif` must be added; `max-file-count` is per commit, at most 1000; `max-patch-size` is at most 1 MB, so a larger SARIF can't be saved. The docs say files are stored "under `memory/default/` in the branch", so the reader's root may need that prefix (`reference/repo-memory.md`, `pkg/parser/schemas/main_workflow_schema.json`) |
| History as records | `tools.ledger`: immutable JSONL records with a read-only SQLite projection | A working draft. No `target-repo` for Git-backed ledgers was found, so they stay in the workflow's repository (`specs/repo-memory-ledger-specification.md`) |
| A queue with retries | WorkQueueOps: `work-queue.jsonl` on a branch, compare-and-swap writes, priority then FIFO | A worker's effects must stay in its profile's effect scope, the current repository. Work-queue workers can't use standalone `repo-memory`, and need Claim adapters instead (`reference/work-queue.md`). Worth it beyond what one orchestrator run can dispatch |
| Skipping the model | A step writes `{"type":"noop",…}` to `$GH_AW_SAFE_OUTPUTS`, "without incurring any AI inference cost" | Steps run "outside the firewall sandbox" with ordinary Actions security (`reference/cost-management.md`, `reference/steps-jobs.md`) |
| Writing custom properties | None | `repository-custom-properties`: read or none. "write" is rejected by the compiler. A custom `safe-outputs.jobs` entry with its own token could write them (`reference/frontmatter-full.md`, `reference/custom-safe-outputs.md`) |
| Check runs and code scanning | `create-check-run`, `create-code-scanning-alert` | Same repository only, so they can't annotate a target from the central repository |
| gh-aw connectors | Declared endpoints, credentials and typed tools | Experimental. Inputs are scalars or bounded string arrays, and resources must be listed exactly, so a connector suits one call to a portal's API, not a bulk result |

## 4. Where results could live

| Store | History | Readable outside the workflow | Written by a gh-aw worker | Seikika reads it today | Verdict |
|---|---|---|---|---|---|
| **Results branch in the central repository** | Git history; Verified commits through `repo-memory` | With repository read access | Yes: the plain worker commits with an App token; a gh-aw worker uses `repo-memory` with `target-repo` | Yes, from a checkout (`git-files`); through the API with G2 | **Recommended** |
| Custom properties on each repository | None: one current value | In the GitHub UI and API, and rulesets can target them | No: write is rejected; needs a custom job | No | A projection of a level (§5.6) |
| Ledger (`tools.ledger`) | Immutable records | With repository read access, as JSONL | Yes, in the workflow's own repository | No | Promising for run history once it leaves draft. The branch already gives history |
| `cache-memory` | Evicted after 7 days unused | No, only from Actions in that repository | Yes | No | Scratch space only |
| Run artifacts | Per-run retention | With a token, as a zip | `upload-artifact` | No: GitHub `collect` is deferred because artifacts are zip archives ([forges.md](./forges.md)) | Fine for SARIF downloads; a poor index |
| Check runs and code scanning on the target | Per commit | In pull requests | Same repository only | No | Useful only to a workflow inside the target, which the fleet avoids |
| A served portal's ingest API (`POST /v1/ingest`) | In Postgres | Through the portal | With a connector token in a custom job | Yes, as a remote connector | Later, for a served portal that wants results without polling a branch |

The branch wins because it needs nothing new on either side. It has a history people can read,
the commits say which App wrote them, and a branch ruleset with an App bypass keeps everyone else
out.

## 5. The design

### 5.1 The result and its layout

`fleet-result/v1` records the repository, the commit scanned, the tool's name, version and
reproducing command, the run (id, attempt, workflow, URL), the status, and either a summary
(`active`, `suppressed`, severity counts) with a sibling SARIF file, or an error. A failed run is a
result, so a repository whose tool fails stays visible with the reason.

The layout is `<repo>/<tool>.json` beside `<repo>/<tool>.sarif` on `memory/seikika-fleet`, where
`<repo>` is the repository's name in lowercase, matching the inventory's lowercased identities.
That is one writer per file. The directory names the repository, and the file must agree.

### 5.2 Drivers

| Driver | When | How |
|---|---|---|
| **gh-aw orchestrator, plain worker** (recommended) | Scanning, in an organization that uses gh-aw | `seikika-fleet-orchestrator.md` computes the targets in its `steps:` and dispatches `seikika-fleet-scan.yml` with `max: 20`. The worker mints a read token for its one target and a write token for the fleet repository, runs the tool, and commits its own directory, retrying on a moved branch. Its runs are grouped per target, so different targets run in parallel |
| **gh-aw orchestrator, gh-aw worker** | A worker that also needs an agent | `seikika-fleet-worker.md`: App checkout, `repo-memory` with `target-repo`, and per-target `concurrency.group` and `engine.concurrency.group` overrides. Without both overrides, runs queue one at a time |
| **Plain Actions matrix** | No gh-aw at all | One workflow: a job computes the target list, then a matrix job (up to 256 entries) runs the same scan step per target, and a final job commits all results in one push. No model, and no 50-per-run dispatch limit |
| **gh-aw WorkQueueOps** | More targets than one run should dispatch, with retries | Later. Work-queue workers need Claim adapters instead of `repo-memory` |

The result contract is the same for every driver, so an organization can start with the matrix
and move to gh-aw when it wants agents in the loop.

### 5.3 Choosing targets

The portal already decides who needs a scan. A repository missing a result fails `has-result`,
a failed run fails `run-completed`, a misnamed result fails `names-its-repository`, and a stale
result fails `result-current`. The orchestrator filters `seikika report portal -o failures` to
those rules and takes a random 20, so repositories that fail every run can't crowd out the rest.
Other orderings fit the same filter: campaign priority, a custom property such as a tier, or the
oldest result first. The model only dispatches the list it is given.

### 5.4 Reading results

- **Today:** a job checks out the results branch beside the portal, and `builtin:git-files` reads
  it in local mode. The example does exactly this.
- **Proposed (G2):** `githubOrg` gains `results: {repository, branch, tools}` and reads the branch
  through the API tree and blobs at a pinned commit, as it already reads each repository. The
  result then lands on the same `federated-repo` record as the inventory. Counts are computed from
  the SARIF by the same `sarif::by_file` path the runner uses, so the score comes from the tool's
  own findings, not a worker's summary.

### 5.5 Trust

A worker runs a tool on code the portal doesn't control. A result is a child's input, under the
[threat model](./federation-threat-model.md)'s rules.

| Threat | Mitigation | Status |
|---|---|---|
| A worker writes another repository's result | The directory decides the entity; a file that names another repository fails `names-its-repository` and earns nothing for either | In the example |
| A result is forged outside a worker run | Only the App can push to the branch (ruleset with an App bypass). The portal looks up the run id in the central repository and requires the declared worker workflow and a title naming the repository (G3) | G3 proposed |
| A stale result passes | Freshness compares the scanned commit with the inventory's pinned commit, not a clock | In the example (`result-current`) |
| Dropping a repository from the fleet improves the score | Every inventoried repository is scored; no result fails `has-result` | In the example |
| An oversized or malformed result | `repo-memory` size limits and its schema subset at write time; the full JSON Schema and the threat model's bounds at read time | Write side in the sketch; read side G2 |
| Prompt injection from a target's content | No agent runs in the scoring path. The worker ends in a `noop` | In the sketch |
| A broad App token | In the plain worker, the read token is `contents: read` on the one target, and the write token is `contents: write` on the fleet repository, with the private key in a `seikika-fleet` environment | In `seikika-fleet-scan.yml`. The gh-aw worker's checkout uses `repositories: ["*"]`; narrowing it to the target is unverified |

### 5.6 Custom properties as a projection

Custom properties are useful for what GitHub does with them: filtering the organization's
repository list, and targeting rulesets. They are a poor store: one current value, short strings,
no evidence. The portal can project a level onto a property instead, such as
`seikika-zizmor: silver`. [source-of-truth.md](./source-of-truth.md) already plans this as
`writeBack` to `github:custom-property/<name>`. It needs an App permission to write custom property
values, held by the portal, not by any worker.

### 5.7 Where an agent helps

- **Assessments:** a worker that also writes `assessments/<repo>/…` with `seikika assess`, for
  rubric criteria no tool can check.
- **Fixes:** a separate workflow that reads a failing result and proposes one fix per pull
  request, through `create-pull-request` with `target-repo`, as [packages.md](./packages.md) §8
  proposed.

Both read results; neither writes them.

## 6. The worked example

[examples/github-fleet](../../examples/github-fleet/README.md):

| Part | What it proves | How it was checked |
|---|---|---|
| `seikika.yaml` and `fleet.test.yaml` | The portal joins results to the inventory and scores six cases: clean, high finding, stale, failed run, never scanned, and a file that names another repository | `seikika validate` and `seikika test`: 6 of 6 pass. Changing two fixture values made exactly the two matching tests fail |
| `fixtures/fleet.ndjson` | Is the real `git-files` connector's output on `results-branch/` | Generated by `seikika connector records --name fleet` |
| `fleet-result.schema.json` | The contract | Every fixture result validates. A failed result without `error` is rejected |
| `workflows/*.md` | The gh-aw orchestrator and the agent-capable worker | Frontmatter validates against gh-aw's `main_workflow_schema.json` at `2031e79c`. Not compiled, and not run on GitHub |
| `workflows/seikika-fleet-scan.yml` | The recommended plain worker | actionlint 1.7.12 passes. zizmor 1.32.0 with `--persona=auditor` and no config reports nothing, after naming the job and moving the App key into an environment. Not run on GitHub |
| The scan step | Runs and writes a valid result | Both workers' scan steps were run locally on this repository with zizmor 1.32.0: 17 active findings (2 high, 10 medium, 2 low by `zizmor/severity`), and a 114 KB SARIF, over `repo-memory`'s 100 KB default. The `zizmor.json` validated against the schema, and a copy of the portal read and scored it at bronze |

**Not proven:** dispatch, the App tokens and checkout, the commit retry under real contention, the
memory push when the agent never starts, and rate limits under load. gh-aw's compiler wasn't run:
building it from source was declined in this session.

## 7. Proposals

| # | Proposal | Fixes |
|---|---|---|
| G1 | Publish `fleet-result/v1` in `crates/seikika-model/schema/`, with the layout, and document a driver as anything that writes it | Every fleet inventing its own format |
| G2 | `githubOrg.results: {repository, branch, tools}`: read the results branch through the API at a pinned commit, merge onto the inventory's records, and count findings from the SARIF with `sarif::by_file` | A checkout step in the portal's job; worker-side summaries |
| G3 | Verify provenance: look up each result's run in the central repository, and require the declared worker, a title naming the repository, and success; otherwise mark the result `unverified` | Results pushed outside a worker run |
| G4 | A `fleet` package: the scorecard rules from the example as a reusable standard, parameterized by tool | Copying rules into every portal |
| G5 | Ship the drivers: a gh-aw package (`gh aw add`), and a reusable Actions workflow for the matrix | Each organization writing its own orchestrator |
| G6 | Project levels to custom properties through `writeBack` | Filters and rulesets that can't see Seikika's levels |
| G7 | Use the results branch as GitHub's `collect` for forge runs, and let a worker's `seikika report` publication become a child, with the rewind, digest and staleness checks that `reportSources` already apply | The deferred GitHub `collect`; children that skip those checks |

## 8. To verify in a real organization

- That `repo-memory` pushes files written by `steps:` when a `noop` ends the run before the agent,
  and where in the branch they land (the docs say under `memory/<id>/`).
- That the per-target `concurrency.group` and `engine.concurrency.group` overrides let gh-aw workers
  run in parallel.
- Whether a gh-aw `checkout.github-app.repositories` entry can be an expression, to scope the token
  to the one target.
- `dispatch-workflow`'s actual default `max`, given the reference's contradiction.
- API rate limits for an inventory plus N checkouts per run, with the App's installation limits.
- Whether a tool's SARIF ever exceeds 1 MB, the most `repo-memory` can save in one push.

## Sources

- GitHub Agentic Workflows, documentation sources at commit
  `2031e79ca11a0e5bb7873741836e1fdac876a3cd` (github/gh-aw, `docs/src/content/docs/`):
  `patterns/central-repo-ops.md`, `multi-repo-ops.md`, `orchestrator-ops.md`, `batch-ops.md`,
  `deterministic-ops.md`, `workqueue-ops.md`, `memory-ops.md`; `reference/repo-memory.md`,
  `cache-memory.md`, `checkout.md`, `auth.mdx`, `cross-repository.md`, `safe-outputs.md`,
  `custom-safe-outputs.md`, `concurrency.md`, `rate-limiting-controls.md`, `cost-management.md`,
  `steps-jobs.md`, `work-queue.md`, `connectors.md`, `frontmatter-full.md`;
  `specs/repo-memory-ledger-specification.md`, `work-queue-specification.md`,
  `connector-specification.md`; and the workflow schema `pkg/parser/schemas/main_workflow_schema.json`.
- Seikika: [github-org-federation](../../examples/github-org-federation/README.md),
  [federated-storage.md](./federated-storage.md), [forges.md](./forges.md),
  [federated-actions.md](./federated-actions.md), [source-of-truth.md](./source-of-truth.md),
  [packages.md](./packages.md) §8, [seikika-and-tools.md](./seikika-and-tools.md),
  [federation-threat-model.md](./federation-threat-model.md), and the runner's SARIF slot
  ([runner-connector.md](../reference/runner-connector.md)).
