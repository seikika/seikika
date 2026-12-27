---
date: 2026-12-25
---

# Setting up a portal from catalog files, round 2

**Setup.** Ten fresh agents set up a portal over 48 entities, five with Seikika at `7c65aa84` and five
with Backstage 1.58.0. Each product's documentation held a guide for the task. All ten passed. Seikika lost on tool calls.
Time and tokens were inconclusive, with Seikika's medians higher. [Results](../../experiments/setup-ab-2/RESULTS.md) ·
[adjudication](../../experiments/setup-ab-2/ADJUDICATION.md)

**Checked by hand** with the programs of that commit, on Postgres 16 and a copy of `examples/backstage-files` that names a person as
administrator:

- `{user: user:grace@acme.example, relation: admin, object: portal:acme}` gives `"admin":true` at `/v1/me`. A `read` token for
  that person got every field of components and users.
- A `read` token for Ada, who is not an administrator, got every entity. `email` on users and `apiSuppliers` on components were redacted, and nothing else.
- A connector whose `root` is missing leaves an empty catalog. `/readyz` reports ready and the log names no
  cause, although `connector records` does. This adds to [#837](https://github.com/seikika/seikika/issues/837).
