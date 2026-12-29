---
id: D01MAP5TP17954JK72MGCES2FCJ
decided: 2026-12-25T08:42:08Z
---

# Several instances share connector control, and one leads

## Context and Problem Statement

This supersedes two answers of [D01M938EYJJEDCA61SXAB3YS1F7](./D01M938EYJJEDCA61SXAB3YS1F7.md):
"connector commands stay in memory" and "a portal that runs connectors runs as one instance". The
rest of that decision stands. In particular, a run that may have had its effect is never replayed.
It was made in a coding session and awaits the owner's review in the pull request.

**Problem.** Snapshots, permissions and action runs were already safe on several instances. Connector
commands, cursors and the processes that read sources lived in one instance's memory. A portal with
connectors therefore had to run as one instance, and every crash or upgrade was an outage. Backstage
runs on identical replicas that share a database.

## Decision Outcome

**Decision.**

| Question | Answer |
|---|---|
| Who runs connectors? | One instance leads. It runs the in-image connectors, schedules reads and delivers commands. The others serve reads and actions, and pass connector requests to it |
| How is the leader chosen? | A lease row in Postgres, 10 s long and renewed every 3 s. Only an instance whose policy is the published one may take it, so connector control moves with an upgrade |
| What stops two leaders? | Each lease has a term, and every write checks the term in its own transaction. A leader that was frozen or cut off can store nothing after a takeover, whatever its clock says |
| Where is the state? | In Postgres, as one document per connector and per command, stored before a command is delivered. The hub's rules stay in memory and unchanged (`HubCore`) |
| How do other instances reach the leader? | Through rows in Postgres. The reply is written in the same transaction as the effect, so a caller that gives up knows whether the request happened |
| What happens to work in progress when a leader dies? | Reads are delivered again. A delivered run fails with its effect unknown, unless its action is idempotent. Remote connectors keep their work and report it to the next leader |
| What does a planned stop do? | The instance reports not ready, accepts no new runs, finishes what it is running and hands the lease over |

## Considered Options

**Alternatives.**

| Option | Why not |
|---|---|
| A Postgres advisory lock for leadership, as publication uses | It fences only what runs on the connection that holds it, and a frozen process keeps it until TCP gives up |
| Give each connector its own leader | It would spread load, but connectors are I/O bound and small. One lease is simpler to reason about, and terms can be split per connector later |
| Direct HTTP between instances | It needs addresses, a shared credential and network policy. Every instance already reaches Postgres |
| Redis, NATS or etcd | A second required service (G1) |
| Run connectors in a separate deployment | It moves the single instance instead of removing it, and in-image connectors carry out actions |

## Consequences

**Limits.** After a crash, connector work pauses until the lease ends: 8 to 12 s in our runs. Reads
continue. One instance runs all in-image connectors, so more instances do not make a sync faster. The
first upgrade from a release without the lease must stop the old instances first, because they do not
check it. File-backed action stores still need one instance.

## Confirmation

**Evidence.** [`scripts/connector-ha-acceptance.py`](../../scripts/connector-ha-acceptance.py) kills,
freezes and replaces instances in the middle of scans and runs, and
[`scripts/m2-acceptance.sh`](../../scripts/m2-acceptance.sh) runs it in CI. The
[high-availability example](../../examples/high-availability/README.md) ran on Docker Compose and on
Kubernetes under traffic. The design is [connector-control.md §9](../design/connector-control.md).

**Owner and reopening.** The maintainers own this. Reopen it when one leader cannot keep up with a
portal's connectors, when a pause of about 10 s after a crash is too long for a real portal, or when
the polling costs more than notifications would.
