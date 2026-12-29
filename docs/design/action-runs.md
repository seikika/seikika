# Action Runs: Preview, Confirm, and "Done Means Observed"

*Status: design, 2026-11-20 (decision D49). Builds on [plan.md](../plan.md) §4.3,
[frontend.md](./frontend.md) (action UIs), [action-entities.md](./action-entities.md) and the
[approved GitHub Apps example](../examples/approved-github-apps.md). Uses
[connector-control.md](./connector-control.md) for verification.*

> **Implementation status (D01M86BY3YQX3SA1W99QXF1QA1H):** built, with federation, as
> [federated-actions.md](./federated-actions.md) describes: run states, confirm tokens, the
> `command`, `change`, `github-workflow`, `gitlab-pipeline`, `connector`, `webhook` and federated
> executors, approvals and
> postcondition verification, in `seikika run` and `seikika serve`. The independent review that
> D64 asked for is [self-service-review.md](../self-service-review.md); its fixes are folded in
> here and in v1-spec §6.6 and §7.5. Built differently from this design: confirm tokens also bind
> the requester and entity and are single-use in a server; approvals are refused over MCP and from
> personal access tokens (D57); `timed_out` is emitted, `compensated` is not yet; a `change` can land on its base once approved
> (`land: push`) and is verified by the base. Runs in `serve` are written through to Postgres or
> the state directory and survive a restart. Durable step execution is out of core Seikika
> (D01M938EYJJEDCA61SXAB3YS1F7): an interrupted dispatch fails with its effect unknown, and long
> work belongs to a detached executor. Actions are commands on the connector protocol
> (D01M93WWPNRQ4ZACJ7HX61CPY54): the `in-image` and `http` executors, executor protocol v1 and
> `verify: true` are gone, and verification honours `expect.refresh` (§4, §5).

---

## 1. Conclusion

**An action run succeeds only when Seikika has observed its effect.** Handing a message to an executor,
a queue or a workflow is *dispatch*, not completion. The maintainer's Port experience was the
opposite: a Kafka message was posted and the run counted as complete, even though the work hadn't
succeeded and might still fail.

Every run follows one lifecycle, the same in API, MCP, CLI and UI:

```
draft → previewed → [awaiting_approval] → confirmed → dispatched → running
      → executor_succeeded → verifying → succeeded
                                       ↘ failed | timed_out | unverified | cancelled | compensated
```

Three mechanisms make this work:

1. **Preview, then confirm, bound together.** Users and agents see exactly what will happen, and the
   confirmation is valid only for that preview (§3).
2. **A real executor contract:** `preview`, `run` with progress and `cancel` (§5), so executors
   report outcomes instead of accepting messages.
3. **Verification against the catalog:** each action declares postconditions in CEL. After the
   executor reports success, Seikika asks the relevant connector for a scoped refresh, recomputes, and
   checks the postcondition (§4).

## 2. Run states

| State | Meaning | Shown as |
|---|---|---|
| `previewed` | Inputs validated, policy and approvals evaluated, effects listed | The preview panel |
| `awaiting_approval` | Waiting for approvers; stored with the run, on no timer, and re-checked when each approval arrives | Who must approve, and why |
| `confirmed` | The requester confirmed this exact preview | — |
| `dispatched` | The executor accepted the run (it has an id) | "Started" |
| `running` | Progress events, steps and logs arriving | A live timeline |
| `executor_succeeded` | The executor says it finished | "Checking the result…" |
| `verifying` | Scoped refresh + postcondition evaluation | "Checking the result…" |
| **`succeeded`** | **Postconditions hold at a snapshot after the run** | Success, with the snapshot "as of" time |
| `failed` | The executor failed, or a postcondition is false | The error or the unmet postcondition, with links |
| `timed_out` | No terminal executor status or verification within the deadline | Explicit, never shown as success |
| `unverified` | The executor reported success but Seikika could not observe the effect (no postcondition, no refresh capability) | A distinct warning state; never rendered as plain success |
| `cancelled` / `compensated` | Stopped by a user, or undone by a declared compensation | — |

Runs are durable records, not durable workflows ([D01M938EYJJEDCA61SXAB3YS1F7](../decisions/D01M938EYJJEDCA61SXAB3YS1F7.md),
superseding D39). A run and its spent token are committed before dispatch, and every transition is
written to `seikika.runs` under a Postgres advisory-lock lease that fences the run's owner. The
reconcile loop re-checks dispatched and verifying runs every 10 seconds; an approval wait is run state
re-checked when each approval arrives. A non-detached run that a restart or a dead
owner cut off while its executor worked is failed with its effect unknown and is never replayed. Once the
executor has returned, its outputs and `verifying` are saved, and the loop continues the check after a restart. Long, multi-step or retrying
work belongs to a detached executor (a CI workflow, or an engine behind a `ci:` host), which receives an
idempotency key and is polled with `status`.

## 3. Preview and confirm

- **Two preview layers:**
  - **Seikika preview (always, fast):** schema validation, `enumFrom` eligibility, policy, approval
    path, blast radius from the catalog. Target p95 ≤ 150 ms ([frontend.md](./frontend.md) §6).
  - **Executor preview (when supported):** the executor computes the concrete effects with read-only
    calls, for example "Renovate will get `contents:write` on 1 repository". It streams into the panel
    and is cached by `(inputs hash, snapshot id)`.
- **Structured effects:** a preview is a list of intended changes (resource, operation, before → after,
  permissions granted), plus blockers and warnings. UI, MCP and CLI render the same structure.
- **Confirmation token:** `hash(action version, inputs, preview effects, snapshot id)`, short-lived. Run
  creation requires it. If the catalog or the executor preview changed meanwhile, Seikika returns
  `preview_stale` with the new preview instead of running.
- **Agents:** the MCP tool returns the preview and a token on the first call. The client shows it to the
  user (MCP elicitation where the client supports it) and calls again with the token. Destructive
  actions always need this two-step flow.

## 4. Verification ("done means observed")

Actions declare what must be true afterwards:

```ts
seikika.action("install-approved-app", {
  scope: "day2", on: "repository",
  inputs: { app: seikika.schema.enumFrom("approvedApps(entity)") },
  executor: { type: "connector", connector: "github" }, // the connector that reads installations
  expect: {
    // CEL over the catalog after the run
    postcondition: "entity.installedApps.exists(a, a.slug == inputs.app)",
    refresh: [{ connector: "github", kind: "installation", ids: "[entity.externalId('github')]" }],
    within: "2m",
  },
});
```

After `executor_succeeded`:

1. Seikika issues the declared `refresh` commands with `verification` priority
   ([connector-control.md](./connector-control.md) §5).
2. It waits for `complete`, then for the snapshot that contains the results.
3. It evaluates the postcondition at that snapshot: true → `succeeded`; false → `failed` with the
   observed values; nothing to observe → `unverified`.

A refresh names its scope by `ids` (CEL that yields external ids) or by `selector`, one or more
`field == expression` terms joined by `&&` whose fields are record fields: `app == inputs.app`
becomes the selector `{"app": "renovate"}`. The connector must register that scope for the kind;
otherwise the refresh is skipped with a warning. While it polls, Seikika asks again at most every
15 s. An action with no `expect.refresh` re-reads the records behind its entity.

Verification also fixes the stale-page problem: when the run ends, the catalog already shows the
effect, because the run waited for the snapshot that contains it.

`seikika plan` flags actions with no postcondition, and the meta catalog's action scorecard penalises
them, so `unverified` is a visible, deliberate choice.

## 5. Executor contract and fidelity tiers

| Operation | Purpose |
|---|---|
| `preview(inputs, entity) → effects, plan` | Read-only; optional but strongly encouraged |
| `run(inputs, run_id, confirmed effects, plan)` | Does the work, or starts it and says where it carries on |
| progress events | Steps, logs, percentage; via the connector session, or the CI's run API |
| terminal status | `succeeded | failed` with outputs or error |
| `cancel(run)` | Best effort |

Executors differ in how much of this they can do, and the UI shows the difference honestly:

| Executor | Preview | Progress / status | Cancel | Verification | UX tier |
|---|---|---|---|---|---|
| **Connector** (the connector that reads the system, D01M93WWPNRQ4ZACJ7HX61CPY54) | Native, with a `plan` | Native, streamed; a tracked record for long work | Yes, when declared | Refresh + postcondition | **Best** (default for rich actions) |
| **GitHub Actions** (`workflow_dispatch`) | Seikika preview only, or a separate dry-run workflow (slow) | Run id from dispatch (`return_run_details`, GitHub changelog 2026-02-19 [S]); status via the Runs API and `workflow_run` webhooks | Yes (cancel run API) | Refresh + postcondition | Good; previews are coarser |
| **Webhook / queue (fire-and-forget)** | Seikika preview only | None until a callback | No | **Required:** refresh + postcondition, or the action must declare `unverified: true` | Acceptable only with verification |

A webhook or queue publish is never treated as completion: without a postcondition, its runs end as
`unverified`.

**What is built.** An action is a command on the connector protocol
([connector-control.md](./connector-control.md) §4,
`crates/seikika-model/schema/connector-messages.schema.json`). One tool both reads a system and
changes it, on one session:

- **Offering actions.** The connector lists each action in `register.capabilities.actions` with
  `{preview, cancel}`, and the portal's `welcome` lists the `actions` feature. A manifest action
  names it with `executor: {type: connector, connector: <name>, identity: user|service}`. Only the
  principal travels (`identity: {mode, principal}`): a tool that acts for a user keeps that user's
  token in its own store (D01M93GXHGQVMN7Q3B32YEERTHZ).
- **Preview** is a `preview` command. The connector completes with `effects`, `warnings`, `blockers`
  and an optional opaque `plan` (at most 64 KiB), and reports no records. The confirm token covers a
  digest of the plan, and the `run` carries it back. Without `preview: true`, Seikika previews its
  own layer and says so.
- **Run** is a `run` command with `run_id` and `confirmed_effects`. The connector reports the
  records it changed, `progress`, and completes with `outputs` and `effects`. An effect it reports
  that the requester did not confirm (same resource and operation) fails the run.
- **Delivery.** A run is delivered once: a lost session or a retryable failure fails it with its
  effect unknown, unless the action is annotated `idempotent`, in which case it is delivered again
  like a read.
- **Long work.** A run that carries on after `complete` names a record it can refresh
  (`tracks: {kind, externalId}`; the kind must be one of the connector's `records`), and may say
  where in `ack.external`. The run stays `dispatched`, and each recheck refreshes that record at
  verification priority until `data.state` is `succeeded` (its `data.outputs` join the run's),
  `failed` or `cancelled`.
- **Cancel** sends the protocol's `cancel` for the run's command, when the connector declares
  `cancel: true`. The CI executors call the cancel API of the workflow run or pipeline instead.
  Cancel is best effort, and its answer becomes the `cancelled` event's note.
- **Hosts.** `seikika serve` reaches the connector through its hub, whatever its transport, so a
  remote connector acts over long-poll with no inbound port. `seikika run` in a checkout starts the
  in-image connector for each command. A `ci:` host of `type: http` is the same protocol over one
  HTTP request per command.
- **`webhook`** POSTs the `run` command and treats a 2xx response as delivery only.

Executor protocol v1 (`executor-messages.schema.json`: `preview_result`, `accepted`, `status`,
`verify`, `verify_result` and the rest) and the `in-image` and `http` executors were deleted with
D01M93WWPNRQ4ZACJ7HX61CPY54; `seikika validate` names the replacement.

## 6. Interfaces

- **API:** `POST /v1/actions/{name}/previews` → preview + token; `POST /v1/actions/{name}/runs` with the
  token; `GET /v1/runs/{id}` with SSE events.
- **MCP:** `preview_action` / `run_action` (or a per-action tool with `confirm_token`); long runs are MCP
  tasks; the final result includes the verification outcome and snapshot id.
- **CLI:** `seikika run <action> --preview`, then `--confirm <token>`; `seikika runs watch <id>`.
- **UI:** the live preview panel and run timeline from [frontend.md](./frontend.md), with
  "checking the result" as a visible step and the final page rendered at the verified snapshot.
- **Notifications:** approvers hear while the run waits for them, and the requester hears when it ends
  ([notifications.md](./notifications.md#8-the-inbox-as-built)).

## 7. Testing (G2)

- **Preview snapshot tests:** the structured effects for fixture inputs.
- **Postcondition tests:** for each action, a simulated executor plus a simulated connector refresh;
  assert `succeeded`.
- **Failure injection:** the executor reports success but the effect is missing → `failed`; the
  connector times out → `timed_out`; no refresh capability → `unverified`. A run must never reach
  `succeeded` without the postcondition holding (to be added as a named property in
  [verification.md](./verification.md)).
- **Stale preview:** state changes between preview and confirm → `preview_stale`.

## Sources

- GitHub: [Workflow dispatch API now returns run IDs](https://github.blog/changelog/2026-02-19-workflow-dispatch-api-now-returns-run-ids) (2026-02-19; github.blog is blocked here, so this is from search excerpts; verify the response schema before relying on it).
- [plan.md](../plan.md) §4.3 (the earlier run states and dry-run requirement, which this replaces),
  [frontend.md](./frontend.md), [ocean.md](../ocean.md) (Ocean's async completion via webhooks).


### Served run visibility and local command limits

A basic entity viewer receives a run's ID, action, entity, state and start time. Requesters, portal administrators and visible-entity detail readers can read the full record. Snapshot diagnostics and catalog-wide counts require administrator access.

The program declared by a command or change action has 60 seconds during preview and 600 seconds during the run phase. Each output stream has a 1 MiB limit. A failed command records its exit status. On Unix the worker ends the process group when the command finishes or exceeds its budget. File-backed run records live in an owner-only directory.
