---
id: D01MATQ2K6AEKJG40KF302TC2YC
decided: 2026-12-27T02:55:35Z
---

# A changed policy takes over by itself, and a replaced one needs an approval to return

## Context and Problem Statement

This is top-down work, on the central portal, and about the box. Logan (owner) decided it on 2026-12-27,
from the options in [policy-rollouts.md](../design/policy-rollouts.md).

After any edit of the manifest, also of a title, a portal with a database served nothing until
`SEIKIKA_REPLACES_POLICY` named the policy it replaced. Four agents that followed the guides stopped there.

## Considered Options

- Let a changed policy take over by itself, and ask only before a replaced one returns.
- Keep the approval for each edit.
- Ask only when the access model or what yields relationships changed. This depends on a list of harmless
  parts: a gap in it would change access in silence.
- Record replaced policies in place of served ones, which misses those that an older release replaced.

## Decision Outcome

Chosen: the first option.

| Question | Answer |
|---|---|
| Which policy may take over by itself? | One that this database never served, under any digest that a release gave it |
| Which needs `SEIKIKA_REPLACES_POLICY`? | One that the database served before. So an old instance that restarts cannot take the portal back, and a rollback stays a deliberate step |
| Can every change still need an approval? | Yes, with `SEIKIKA_POLICY_CHANGES=approved`. The Cloudflare example sets it, because its build approves each change |
| How does the database know? | `seikika.served_policies` holds each digest it served. The snapshots count too, for releases that do not know the table |

This supersedes the row "What about any other digest?" of
[D01MARYC6RBCAS0DKXAB322W0MW](./D01MARYC6RBCAS0DKXAB322W0MW.md). The digest itself stays as decided there.

## Consequences

A changed access model goes live with the restart and no further question. The log names
both digests. Whoever deployed the manifest could set the variable too, so the approval never decided who may
change a policy.

## Confirmation

`crates/seikika-store/tests/served_policies.rs` restarts instances in many orders against
PostgreSQL. Steps 10 of M3 and 7 of M2 do it with whole servers.

Reopen this when an access change goes live that nobody meant to deploy, or when a policy that was replaced is
served again without an approval.
