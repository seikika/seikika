---
id: D01MATYYW1A7YJRTFMZZMD6BPJF
decided: 2026-12-27T05:30:00Z
---

# The portal remembers what an identity provider sent, and a person is found by a permanent ID

## Context and Problem Statement

This is operator work, top-down. Points 1 to 3 are about the box, points 4 to 6 about a tool: the SCIM connector. It
was decided in a coding session and awaits the owner's review in the pull request.

**Problem.** Entra ID and Okta send differences with PATCH, look people up before they create them, and never send
again what they believe is stored. The connector had neither PATCH nor lookups, and kept its IDs
in memory, so it needed everything again after a restart.

## Considered Options

**Alternatives.** A database of its own would give the connector a second store that can disagree with the catalog
after a crash. A volume does the same and fits one replica. `connector_state` holds one string for the whole
connector, so each change would write all of it. Reading everyone from Microsoft Graph or Okta's API, as Backstage
does, needs a credential that can read the directory, and shows a removal only at the next read. It stays possible
beside this.

## Decision Outcome

**Decision.**

1. A remote connector can store records of the kind `connector-memory`. The portal keeps them for that connector
   alone, in the same transaction as its catalog records, and gives them back at
   `GET /v1/connectors/{name}/records`. They are in no snapshot, so no mapping, page or query can show them.
2. A record or delete can carry `if_version`. If the stored record is at another version, nothing of the batch is
   stored and the answer is 409 `record-changed`.
3. `welcome` lists both as `memory`. A store that cannot do it, such as an adapter process, does not list it, and the
   portal refuses such batches.
4. The SCIM connector keeps every resource there and nothing only in its process. Each batch moves one revision
   record on with `if_version`, so a late or repeated request, or a second connector, cannot put back a member who was
   removed. An answer that reports success means that the change is stored.
5. A person who is deactivated or deleted has no record and is in no group. A deleted ID cannot come back.
6. `SEIKIKA_SUBJECT_EXTERNAL_ID` lets a sign-in claim that never changes, such as `oid` or `sub`, find the one `User`
   whose `externalIds` hold it. Logins and emails can change hands, and Microsoft advises against using them for
   access.

## Consequences

A restart of the connector or the portal loses nothing, and several connectors can run at once. After an upgrade, the
operator provisions everyone again and starts the connector once with `--remove-unprovisioned`. A portal whose store
cannot keep a memory cannot run this connector. A personal access token issued under a login still outlives the person.

## Confirmation

**Evidence.** The connector's tests speak SCIM to the handler over the real in-memory store. The store contract runs
on memory and Postgres. `scripts/scim-acceptance.py` changes people and groups at random through two connectors and two
portal instances while processes are killed, answers are lost and batches arrive late, and then compares what each
person can open with what the provider holds. Without point 2 the same script fails.
[Method and results](../research-log/2026-12-27-scim-from-entra-and-okta.md) No tenant of Entra ID or Okta was used.

**Owner and reopening.** The connector maintainers own this. Reopen it when a real tenant sends
something that the connector refuses or reads wrongly, when a portal needs members of groups that Entra ID does not
send, or when another connector needs a memory that several writers share.
