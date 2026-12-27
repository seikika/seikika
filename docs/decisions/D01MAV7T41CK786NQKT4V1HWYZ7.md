---
id: D01MAV7T41CK786NQKT4V1HWYZ7
decided: 2026-12-27T07:52:59Z
---

# A shared server takes its approval key from the environment

**A server that is not in `dev` mode signs the approvals it passes to child portals only with the
key in the variable that `federation.signingKey` names. It neither makes nor reads a key of its
own.** `seikika run` in a checkout and a server in `dev` mode still make one on first use and keep
it under the state directory.

1. **Why.** The portal's other secrets reach it from the environment or a secret store and stay in
   memory (D01M8VTR44WHRZXHKDKCWYZ7JP0). The approval key now follows the same rule. A key made by
   one server was also never enough for several, because children pin one key.
2. **Why not refuse to start.** The portal still serves its catalog and its own actions. Only
   actions of children that need its approval are blocked, and the preview and the log say what to
   set.
3. **Why `dev` keeps it.** There a caller says who they are, so the key protects nothing further,
   and the practice guide works without preparing a secret.
4. **What an upgrade needs.** A parent that relied on the kept key logs an error at start. Its
   operator creates a new key, sets the variable, replaces the old key in each child's
   `federation.acceptApprovalsFrom` and deletes the old file. The server never picks up the old key
   by itself.

**Owner:** the maintainers of the actions runtime. **Alternatives:** refuse to start without the key,
which stops a catalog over a feature it may not use; keep the key in Postgres, which gives it to
everyone who can read the database. **Evidence:** `a_shared_server_signs_only_with_the_key_it_is_given`
in `crates/seikika-cli/tests/serve.rs`. **Reopen** when connectors run as another user than the
server, or when the server can sign with a key a secret manager keeps.

Details: [federated-actions.md](../design/federated-actions.md),
[connector-control.md](../design/connector-control.md).
