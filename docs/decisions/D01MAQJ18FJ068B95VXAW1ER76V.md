---
id: D01MAQJ18FJ068B95VXAW1ER76V
decided: 2026-12-25T21:10:00Z
---

# Events, metrics and logs are read when asked for, and never stored

## Context and Problem Statement

This is top-down work, on the central portal. The `read` command is about the box, and the `kubernetes`
connector's answers to it are about a tool. It was made in a coding session and awaits the owner's
review in the pull request. [Design](../design/kubernetes-workloads.md)

**Problem.** [D01MAP48TAJWBHMQ4JQ8W2V42N0](D01MAP48TAJWBHMQ4JQ8W2V42N0.md) left out logs, events and pod
metrics, which Backstage's Kubernetes plugin shows. It also decided that the portal never calls a cluster
while it answers a request. Events and metrics change by the second. A log can hold secrets, so a copy in
the portal's store would be a new place to leak them from.

## Decision Outcome

**Decision.** This replaces that one answer of the earlier decision, for these three only. Workloads are
still read on an interval.

| Question | Answer |
|---|---|
| Who reads? | The connector. The portal server still holds no cluster client |
| How is it asked? | A new command, `read`, about one record, for a connector that lists `capabilities.reads` |
| Where does the answer go? | To the reader. The connector runs as a process of its own for that read, so the answer never enters the hub, Postgres or a snapshot |
| Who may see events and metrics? | Whoever the workloads answer shows that workload |
| Who may see logs? | Nobody, until the rule's `logs` names a facet and the cluster's role allows `pods/log`. A reader needs the workload and that facet |
| What of events that quote a container? | Their text is for readers of logs. Others get the event without it |
| Which pods? | Those the cluster says the workload controls, checked at each read |

## Considered Options

**Alternatives.**

| Option | Why not |
|---|---|
| Collect events and metrics into the records | Each read would change every record, so every interval would publish a new snapshot. They would still be a minute old |
| Send `read` through the hub, like `preview` | On a portal with several instances the hub's calls and commands are rows in Postgres, so a log would be stored. A session runs one command at a time by default, so a reader would wait for a full scan |
| A proxy to the API server, as Backstage has | Its permission is one for every request to every cluster. The entity's own permission could not limit it |
| Remove secrets from logs by pattern | It misses what it does not know, and people would trust it |
| Logs on by default, for owners | The person who installs the package would open logs without deciding to |

## Consequences

**Limits.** Only connectors that run in the image can be asked, so a portal that reads a cluster through a
remote connector shows no events, metrics or logs. A log does not follow. There is no shell. Each live read
starts a process, at most eight at once on each instance.

## Confirmation

**Evidence.** `mise run acceptance:kubernetes` passed against a real k3s v1.34.1 with its metrics server and
against the stand-in that CI uses. The
[trial record](../research-log/2026-12-25-read-pod-logs-events-and-metrics-from-a-real-cluster.md) has the rest.

**Owner and reopening.** The portal maintainers own `read` and the `logs` setting, and the connector
maintainers own the answers. Reopen it when an operator needs live reads from a remote connector, when
eight at once is too few, or when text a container printed reaches someone who may not read its logs.
