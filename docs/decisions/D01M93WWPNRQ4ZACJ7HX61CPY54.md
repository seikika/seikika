---
id: D01M93WWPNRQ4ZACJ7HX61CPY54
decided: 2026-12-05T20:40:00Z
---

# Actions are commands on the connector protocol, and executor protocol v1 is deleted

## Context and Problem Statement

This is about the box: how Seikika carries an action to the tool that performs it. It changes
[action-runs.md](../design/action-runs.md) §5 and [connector-control.md](../design/connector-control.md),
and supersedes the executor message contract of v1-spec §7.5. It keeps the credentials rule of
D01M93GXHGQVMN7Q3B32YEERTHZ (no credential on the wire) and the federated runs of
D01M86BY3YQX3SA1W99QXF1QA1H.

**Problem.** Actions had their own protocol (`executor-messages.schema.json`, eleven message types)
beside the connector protocol, for the `in-image` and `http` executors:

- No shipped tool spoke it. Only test scripts and the CI bridge did. The reference portal's `github-apps`
  executor binary did not exist.
- It had no handshake or version negotiation, ran one process per message, skipped bad lines
  silently and set no deadline on stdio. It treated `error` as a final reply, which the schema did
  not define.
- `identity.credentials` was specified and unused, and contradicted D01M93GXHGQVMN7Q3B32YEERTHZ.
- `expect.refresh` was parsed and ignored. Both run observers took `_: &Expect` and re-read only
  records already behind the entity. `install-approved-app` never asked for the new installation.
- The tool that changes a system usually also reads it. The reference portal gave the same GitHub
  App key to two processes, and the action's check refreshed the connector it duplicated.

## Decision Outcome

**Decision.** One tool both syncs and acts, on one session.

| Question | Answer |
|---|---|
| How does a tool offer actions? | `register.capabilities.actions` maps each action name to `{preview, cancel}`. The portal's `welcome` lists the `actions` feature. A manifest action names it with `executor: {type: connector, connector: <name>, identity}` |
| Preview | A `preview` command (`action`, `action_version`, `entity`, `inputs`, `identity`, `related`, `deadline`). The tool completes with `effects`, `warnings`, `blockers` and an optional opaque `plan` of at most 64 KiB. It must report no records. Without `preview: true`, Seikika previews its own layer only and says so |
| Confirmation | The confirm token's basis includes a digest of `plan`. The `run` carries the same `plan` back, so the tool runs what was previewed |
| Run | A `run` command adds `run_id` and `confirmed_effects`. The tool acknowledges, may name where the run carries on (`ack.external {id, url}`), reports `progress` and the `record`s it changed, and completes with `outputs` and `effects`. A reported effect that nobody confirmed (same resource and operation) fails the run |
| Delivery | A run is delivered once. After a lost session or a retryable failure it fails with "effect unknown", unless the action is annotated `idempotent`; then it is delivered again like a read |
| Verification | No `verify` message and no `verify: true`. After a run, Seikika sends a `refresh` at verification priority for each `expect.refresh` (`ids` as CEL yielding external ids, or `selector` as `field == expression && …`), at most every 15 s while it polls. It then checks the postcondition. Without `expect.refresh` it re-reads the entity's own records |
| A run that carries on | No `status` message. The run completes naming a record it can refresh, `tracks: {kind, externalId}`, and stays `dispatched`. Each recheck refreshes that record until `data.state` is `succeeded` (its `data.outputs` join the run's), `failed` or `cancelled` |
| Cancel | The existing `cancel` command, for a delivered run or a tracked one, when the tool declares `cancel: true` |
| Identity | `{mode: user|service, principal}`. Nothing else. A tool that acts for a user keeps that user's token in its own store |
| Hosts | The server reaches the tool through its hub, whatever the transport, so remote connectors act over long-poll with no inbound port. `seikika run` in a checkout starts the in-image connector for each command. The CI bridge (`ci:` host `type: http`) POSTs a `welcome` and one command as NDJSON and reads back the `register` and replies |
| Kit | `seikika connector test` previews each action that declares `preview: true` and requires that it reports no records, and requires that a `run` of an unlisted action fails without acting. It never runs a listed action |
| What stays | `command`, `change`, `github-workflow`, `gitlab-pipeline`, `webhook` and federated runs. A `webhook` POSTs the same `run` command body |

## Pros and Cons of the Options

**Alternatives.**

| Option | Verdict |
|---|---|
| Add actions to connectors and keep executor v1 beside them | Two protocols indefinitely, and the unused parts stay |
| Unify, and keep `in-image` and `http` working through an adapter until 1.0 | Recommended first. The owner chose deletion: no tool outside this repository speaks v1, so the adapter would protect nobody |
| **Unify and delete v1 now** | **Chosen.** Breaking for a manifest that names `in-image` or `http`. `seikika validate` names the replacement |
| Keep a `status` command for runs that carry on | Simpler to build, but it is one message only actions use. A tracked record reuses refresh, the cache and the catalog |

## Consequences

**Consequences.**

- `executor-messages.schema.json`, `executor/protocol.rs`, the `in-image` and `http` executor types,
  `verify: true` and `seikika install`'s executor packages are gone. A connector package is the one
  thing a portal installs for an action.
- The tracked record's kind must be declared in the connector's `records`, or it is quarantined.
- The Rust SDK, the sandbox JavaScript runtime and the conformance kit speak actions. The Node,
  Python and Go pull SDKs do not yet. Their connectors read only.
- The reference portal's two golden conversations are one: `protocol/install-approved-app.ndjson`.

## Confirmation

**Evidence.**

| Claim | Source | Verified |
|---|---|---|
| One process syncs the catalog and runs actions; runs are claimed, acknowledged, given an external id early, then closed | Port Ocean `port_ocean/ocean.py` L26, L108–112 and `core/handlers/actions/execution_manager.py` (port-labs/ocean `a7cf416`) | Read |
| Splitting sources and destinations into separate programs with separate verbs, and a config-writing message | Airbyte protocol (airbytehq/airbyte-protocol `79375c2`) | Read |
| Observe must not change anything; verification observes again rather than trusting the write | `ExternalClient.Observe`, crossplane-runtime `pkg/reconciler/managed/reconciler.go` L440 (`1a3c847`) | Read |
| Apply receives the plan's private data, and core checks the result against the plan | `internal/terraform/node_resource_abstract_instance.go`, "inconsistent result after apply" (hashicorp/terraform `443ebd7`) | Read |
| Read and write are separate capabilities; unknown keys are ignored; effect annotations are hints; long runs are tasks with cooperative cancel | MCP `docs/specification/2026-07-28/schema.mdx` (modelcontextprotocol `e1effa0`) | Read |
| Dry run is declared per action and runs the pipeline minus the commit | Backstage `plugins/scaffolder-node/src/actions/types.ts` (`supportsDryRun`, `62ea43e`); Kubernetes `SideEffectClassNoneOnDryRun`, admissionregistration `types.go` L134–136 | Read |
| Idempotency is separate from claiming a run | Temporal sdk-typescript (`57c7bb9`) | Read |
| A dispatched remote run hands back an id to watch | GitHub REST description, `return_run_details` (`api.github.com.yaml` L56662–56664) | Read |
| `expect.refresh` was ignored | `crates/seikika-api/src/actions.rs` and `crates/seikika-cli/src/run.rs` at `97ecf993`: `observe(&mut self, run, _: &Expect)` | Read |
| The new protocol carries a preview, a run, a verification refresh and a cancel | `seikika-connect-core` hub tests, the `actions` probes, `executor::connector` tests, the reference portal's `install-approved-app.ndjson` through `tools/validate.py` | Run |
| A JavaScript connector that reads and acts passes the kit | The sandbox `acting` card through `seikika connector test` and through the WebAssembly kit | Run |
