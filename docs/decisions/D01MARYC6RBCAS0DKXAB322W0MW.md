---
id: D01MARYC6RBCAS0DKXAB322W0MW
decided: 2026-12-26T10:00:00Z
---

# An upgrade continues with the same policy, whatever the release changed in its own kinds

## Context and Problem Statement

This is top-down work, on the central portal, and about the box. It was made in a coding session and awaits
the owner's review in the pull request.

**Problem.** A database records a digest of the policy it serves, and an instance with another digest may
replace it only when the operator approves it. The digest covered the kinds that Seikika adds to every
manifest. A release that worded one of them anew therefore changed the digest of every portal. Upgraded from
0.17.0 or 0.19.0, a portal with unchanged files never became ready, and only one warning in its log said why.

## Decision Outcome

**Decision.**

| Question | Answer |
|---|---|
| What does the digest cover? | What the portal declares, the packages it includes, the access model, and the permission tuples that Seikika adds. Not Seikika's own kinds or connectors |
| How does a database from 0.17 to 0.19 continue? | The instance also computes the one digest that those releases gave this document, and may replace that one without approval |
| What about any other digest? | It still needs `SEIKIKA_REPLACES_POLICY` with that exact value. So does the way back to an earlier release |
| How does an operator notice? | `/readyz` and reads answer 503 with the code `policy-not-approved` and what to do. The digests are in the log only, because `/readyz` needs no sign-in |

**Why leaving the kinds out is safe.** The digest protects who may see what. That follows from the access
model and the relationships, and both stay covered. A release that changes how a core kind yields
relationships has to change its tuple templates, which the digest covers.

## Considered Options

**Alternatives.** Accepting any digest whose portal name matches would let a changed access model in without
approval. Asking the operator at each upgrade teaches them to approve digests without reading them. Storing the
whole document would say what differs, and needs a schema change in every release that follows.

## Confirmation

**Evidence.** [The operations rehearsal](../../experiments/operations/README.md) upgrades and goes back, and
`upgrade_policy.py` there repeats it from both releases over five portals.

**Reopen** when no supported upgrade starts from 0.19 (then remove `Source::as_loaded_by_0_19`), or when a
release has to change what a core kind lets people see.
