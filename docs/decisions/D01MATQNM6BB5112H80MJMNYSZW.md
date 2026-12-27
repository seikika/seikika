---
id: D01MATQNM6BB5112H80MJMNYSZW
decided: 2026-12-27T03:30:00Z
---

# The core is what the server links, and capabilities plug into it

This serves maintainers and is about the box. Made in a coding session as a prototype, it awaits the owner's
review in the pull request. It amends one answer of
[the explainers' decision](D01MARC6N546GGPQ37NTQ4F9GHB.md): what the core is.

**Problem.** The core was measured as every crate that `seikika-cli` links, so the command line's tooling
counted as core and nothing stopped the server from calling it. The server crate also named documents, tool panels
and workloads in its routes, its snapshot and its MCP tools, so each new capability changed the core.

**Decision.**

| Question | Answer |
|---|---|
| What is the core? | The crates that `seikika-serve` links, except `seikika-capabilities`. It is computed from Cargo |
| How does a capability join? | It implements `Capability` in `seikika-capabilities`, which depends on `seikika-api`. `seikika-serve` is the one place that lists them |
| How does it answer from one snapshot? | It projects its part when a snapshot is published, and the part is swapped with the snapshot |
| Why new crates? | Cargo then refuses a call in the wrong direction. A module boundary would need a check of its own |

**Evidence.** Two builds, before and after, were asked the same questions about five example portals, and timed on
one larger portal. [Research log](../research-log/2026-12-27-the-core-before-and-after-two-moves.md)

**Alternatives.** Running a capability as its own process would send every caller's permissions over the wire, or
trust another process with them. A crate for the command line's standards tooling moves lines without a new
boundary that anyone needs. Secret stores as connectors are circular, because a connector's own token comes from one.

**Limits.** Sign-in and notifications are still in the core, and so are the readers of GitHub and GitLab checks.
The trait has three users in this repository and promises nothing to code outside it.

**Reopen when** a capability needs something the trait does not offer, or an operator wants to run the server without one of them.
