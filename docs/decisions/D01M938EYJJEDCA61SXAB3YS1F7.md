---
id: D01M938EYJJEDCA61SXAB3YS1F7
decided: 2026-12-05T14:06:53Z
---

# Durable workflows are out of core Seikika

## Context and Problem Statement

This supersedes [D22](./D01M7TCJ32D0000000000000000.md) and [D39](./D01M7V8P2VP0000000000000000.md),
and the provision of [D01M8BGQBN0PZ6PE5389FT1W400](./D01M8BGQBN0PZ6PE5389FT1W400.md) that adds a
`seikika-durable` crate with its implementation: there is no such crate. It narrows
[D35](./D01M7V8P2VJ0000000000000000.md) (G3), which lists DBOS among the replaceable defaults.
The designs it changes are [action-runs.md](../design/action-runs.md),
[incremental-computation.md](../design/incremental-computation.md) and
[v1-spec.md](../v1-spec.md) M5, §7.1 and §8.1.

**Problem.** D22 and D39 commit Seikika to DBOS-model durable workflows, in-process on Postgres,
behind a `Durable` contract. v1-spec M5 promises durable workflow tables (§8.1), durable approval
waits, recovery of another instance's workflows and property P12. None of that code exists. What
ships is different and already tested:

| Mechanism | What it does |
|---|---|
| Admission | A run and its spent confirmation token are committed to `seikika.runs` before dispatch, so a token admits one run across instances |
| Lease | A Postgres advisory lock fences each run's owner; the connection that holds the lock writes the run's transitions |
| Interruption | A non-detached run that a restart or a dead owner cut off is failed with its effect unknown. It is never replayed |
| Detached executors | GitHub and GitLab CI, `http`, and `in-image` with `accepted` carry long work, and Seikika polls them with `status` |

[`scripts/action-durability-acceptance.py`](../../scripts/action-durability-acceptance.py), which
[`scripts/m2-acceptance.sh`](../../scripts/m2-acceptance.sh) runs in CI, checks these against two
instances sharing one database. A durable step engine would be a second runtime in the box, for a
job executors already do. It is scope creep in core, and the connector protocol does not need it
either.

## Decision Outcome

**Decision.**

| Question | Answer |
|---|---|
| What does Seikika keep durably? | Records: admission, spent tokens and run history, whose timeline is the run's audit trail (a served audit journal is still deferred). It fences each run with a lease and verifies the outcome. It does not durably execute multi-step workflows |
| Where does long, multi-step or retrying work run? | In the executor: CI, an `http` service, or an engine such as Temporal, Argo or Restate behind the existing executor contract. The executor receives an idempotency key (a `command` executor, the run id) |
| What happens to a dispatch that may or may not have taken effect? | The run fails with its effect unknown. Seikika never replays an effect automatically; a person or agent inspects the target and decides whether to run the action again |
| How do approval waits work? | As run state in `seikika.runs`. Each approval re-checks the run under its lease, and the reconcile loop re-checks dispatched runs. There are no durable timers |
| What happens to the `Durable` contract and DBOS? | Both are removed. DBOS is no longer a G3 default, and no `seikika-durable` crate will be added |
| What happens to connector commands? | They stay ephemeral intents held in memory by the connector hub (below) |
| How many instances may serve a portal? | Actions are safe on several instances that share Postgres. Connector control runs on one instance, so until a decision says otherwise a served portal that runs connectors runs as one instance |

**Connector commands.** A portal restart forgets queued and in-flight commands and cursors. A
requester that was waiting sees its command as unknown and retries. Initial sync on registration
and the freshness loop re-derive background work, and fall back to a full resync when a cursor was
lost. Nothing in the [connector protocol](../design/connector-control.md) depends on durability:
delivery is at least once, with stable command ids and idempotent handling.

## Pros and Cons of the Options

**Rejected.**

| Option | Why not |
|---|---|
| Keep D39 and build `Durable` on [experiments/durable-schema](../../experiments/durable-schema/README.md) | A second runtime in the box that no caller needs; executors already own durability |
| Adopt the DBOS Rust SDK (Q4) | The same objection, plus a pre-production dependency |
| Persist connector commands in Postgres now | The protocol does not need it. If multi-instance connector control is needed later, commands can be stored as plain state, not as workflows |

## Consequences

**Consequences.**

- Q4 is closed: neither the DBOS SDK nor a minimal runtime ([questions.md](../questions.md)).
- Q13 is recast: there is no workflow recovery. Actions already reconcile under a lease, and
  connector control is single-instance.
- P12 is restated: a crash between run steps causes no automatic replay and no duplicate effect
  from Seikika, and executors receive an idempotency key.
- [experiments/durable-schema](../../experiments/durable-schema/README.md) is archived as a rejected
  option. Its files stay as a record.
- The "Durable runtime" parallel track in [AGENTS.md](../../AGENTS.md) is removed.
