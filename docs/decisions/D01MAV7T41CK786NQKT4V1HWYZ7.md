---
id: D01MAV7T41CK786NQKT4V1HWYZ7
decided: 2026-12-27T07:52:00Z
---

# Take a shared server's approval key from the environment

## Context and Problem Statement

A portal that approves its child portals' actions signs each approval. Without `federation.signingKey` it made a key
on first use and kept it under its state directory. The portal's other secrets come from the environment or a secret
store and stay in memory ([D01M8VTR44WHRZXHKDKCWYZ7JP0](D01M8VTR44WHRZXHKDKCWYZ7JP0.md)). A key that one server made
was also never enough for several, because children pin one key. The maintainers of the actions runtime own this.

## Considered Options

- Refuse to start without the key. That stops a catalog over a feature that it may not use.
- Keep the key in Postgres. That gives it to everyone who can read the database.
- Take it only from the environment, and serve without it.

## Decision Outcome

A server that is not in `dev` mode signs only with the key in the variable that `federation.signingKey` names. It
makes and reads no other. `seikika run` in a checkout and a server in `dev` mode still make one on first use. There a
caller says who they are, so the key protects nothing further, and the practice guide needs no prepared secret.

## Consequences

Without the variable the portal still serves its catalog and its own actions. Its children's actions that need its
approval are blocked. The startup log advises setting `federation.signingKey` when the setting is missing.
If it names an unset variable, that warning does not appear. Check the variable in the server environment.

A parent that relied on the kept key logs an error after an upgrade. Its operator creates a new key, sets the
variable, replaces the old key in each child's `federation.acceptApprovalsFrom` and deletes the old file. The server
never picks up the old key by itself.

## Confirmation

`a_shared_server_signs_only_with_the_key_it_is_given` in `crates/seikika-cli/tests/serve.rs` fails if a server uses a
kept key. Reopen this when connectors run as another user than the server, or when the server can sign with a key that
a secret manager keeps.

Details: [federated-actions.md](../design/federated-actions.md) and
[connector-control.md](../design/connector-control.md).
