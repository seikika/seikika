---
date: 2026-12-25
---

# A detached portal that has read its entities

**Problem.** On a new database, `seikika serve --detach` returned with an empty catalog. A valid token used right away got HTTP 403
`identity-unmapped`, because its person was not there yet. A reviewer of setup round 3 met it. No scored run failed from it.

**Checked by hand** with `seikika init --from-catalog` over `examples/backstage-files`, token sign-in, OpenFGA 1.22.1 and Postgres 16 on this machine, in a debug build:

| Start | Before the command returned | First request with a new token |
|---|---|---|
| New database, waiting for every connector | 11.8 s | 200 |
| New database, waiting for connectors that define entities | 2.7 s | 200 |
| Restart on the same database | 1.2 s | 200 |
| New database, and a `root` that does not exist | 2.4 s | Not tried |

The runner took about eight seconds and only adds check results, so the command does not wait for it.

The test in `crates/seikika-cli/tests/serve.rs` has a connector that takes a second. It fails when the wait is taken out. A connector whose
read fails does not hold the command up. [#837](https://github.com/seikika/seikika/issues/837), about a failed first read that is never tried again, is a
separate fault that is already fixed on this branch.
