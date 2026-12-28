---
id: D01M944WKK8VSJEPRFPPDH137R7
decided: 2026-12-05T22:23:43Z
---

# The connector protocol is frozen; Singer and Airbyte are read through adapters; no ELv2 sources and no Postgres connector

## Context and Problem Statement

This is about the box: how Seikika carries third-party connectors and which connectors it builds.
It accepts recommendations 1, 3 and 6 of [connector-adapters.md](../design/connector-adapters.md)
§9 and adds a protocol freeze. It defers recommendations 2, 4, 5 and 7 to the benchmark in
§6. It keeps D01M93WWPNRQ4ZACJ7HX61CPY54 (actions are connector commands) and
D01M93GXHGQVMN7Q3B32YEERTHZ (no credential on the wire).

**Problem.** The connector protocol has more features than any running connector uses. Seikika has
few connectors of its own, while Singer and Airbyte together have hundreds. Most Airbyte sources
use the Elastic License 2.0, and nobody had decided whether Seikika may ship or host them. The
plan also proposed a first-party Postgres connector without evidence that portals need one.

## Decision Outcome

**Decision.**

| Question | Answer |
|---|---|
| Protocol changes | Frozen. Add a message, field or feature only when a connector someone runs needs it, and name that connector in the decision that adds it. Fixes that make the hub keep its stated invariants are not changes |
| Singer and Airbyte | Standard slots, like SARIF and JUnit. A tap's or source's output is read by an adapter (`seikika-connector-singer`, `seikika-connector-airbyte`) that runs the tool unchanged, with its own config file. The tool works the same when taken out of the box |
| Adapter writes | None. An adapter never declares `capabilities.actions`. A change to a system goes through a first-party connector or another executor |
| Adapter snapshots | An adapter closes a snapshot only when it can prove the read was complete, by the rules in connector-adapters.md §3.3. Otherwise nothing is deleted |
| ELv2 sources | Seikika neither ships nor hosts sources under the Elastic License 2.0. An operator may run one in their own deployment through the adapter. A hosted Seikika that runs them needs a legal review and a new decision |
| Postgres | No first-party Postgres connector. None of the four portal catalogs surveyed lists Postgres as a catalog source. An operator who needs table rows uses a Singer tap through the adapter |
| First-party connectors next | Systems whose state a portal shows and changes, starting with Argo CD, whose sync is an action. Each is tested against the real system in a container where its image is reachable |

## More Information

**Deferred to the benchmark** (connector-adapters.md §6): whether adapters offer lookups by external
id, Kubernetes and SonarQube as the next connectors, Airbyte manifests in place of a declarative
HTTP connector, and how an adapter keeps credentials that a source rotates.

## Pros and Cons of the Options

**Alternatives.**

| Option | Verdict |
|---|---|
| Adopt Singer or Airbyte as Seikika's connector protocol | Neither has scoped refresh, completion visible at a snapshot, explicit deletes or delete protection. Reopen if the benchmark shows a pipeline into Postgres ties Seikika on its portal tasks |
| Keep extending the protocol ahead of connectors | More surface to keep compatible, with no running connector to test it against |
| Let adapters run actions through a Singer target or Airbyte destination | A target writes rows, not changes with a preview and a postcondition. It would need preview, effects and verification that neither protocol has |
| **Freeze, adapt read-only, build the connectors portals act through** | **Chosen** |

## Consequences

**Consequences.**

- `seikika-connector-singer` is built first. The Airbyte adapter waits until the Singer adapter
  passes its hermetic tests and the license question is settled for each source an operator picks.
- `seikika-connector-argocd` reads applications and offers `sync` as an action, verified by a
  refresh.
- The research log records which Argo CD images and registries a session could reach, so the
  acceptance test against a real Argo CD is reproducible.

## Confirmation

**Evidence.**

| Claim | Source | Verified |
|---|---|---|
| 606 of 615 Airbyte sources declare ELv2 | `metadata.yaml` of every source in airbytehq/airbyte at `128c721`, in connector-adapters.md §2 | Read |
| Singer and Airbyte lack scoped refresh, snapshot completion and delete protection | connector-adapters.md §2.3; the probes in `crates/seikika-connect-core/tests/probes/` | Run |
| No portal catalog surveyed lists Postgres as a catalog source | connector-adapters.md §5.3 | Read |
| Argo CD's sync request carries `infos`, which the operation keeps | `applicationApplicationSyncRequest.infos` and `v1alpha1Operation.info` in `assets/swagger.json` of argoproj/argo-cd at v2.6.15 and v3.2.0 | Read |
