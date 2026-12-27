---
id: D01M98P6QRFA027AG7C9RZTGEXR
decided: 2026-12-07T16:44:04Z
---

# A portal's identity is its repository's id, claimed by a provider per forge

## Decision Outcome

**A portal's identity is `provider:authority/subject`. For a portal built by a forge's CI, that is
the repository's numeric id on the forge's host, such as `github:github.com/812345601`. A
provider claims it where the report is built, and `seikika report` carries the claim as
`publication.publisher`. A parent pins the identity it expects for each report source
(`reportSources.<key>.publisher`) and refuses a publication from anyone else. Providers are
pluggable: `github` and `gitlab` are built in, one adapter per forge; `declared` names a portal
no forge builds; and a command provider (`federation.identityProviders`) brings any other scheme.
This is about the box: `seikika-identity` carries and checks identity and adds no tool.**

1. **Portals are defined in code, so their repository already names them.** A forge assigns each
   repository an id that it never reuses, unlike a name, which returns after a rename, transfer or
   deletion. The forge's CI knows which repository a job runs for and can attest to it.
2. **Federation trusted bytes without knowing who wrote them.** A `digest` pins staged bytes, not
   their author (federated-storage §10). With a shared store such as DX custom tables, one team's
   workflow could replace another's publication by mistake. A pin per source stops that.
3. **One abstraction, several schemes.** A forge adapter knows its CI's tokens and variables. A
   declared identity serves portals built by a scheduler, a CMDB or a forge without an adapter. A
   command provider lets an organization plug in its own scheme without a Seikika release, the
   way a command report source plugs in a store.
4. **Rejected: portal names as identity.** Names collide across teams and are reused.
5. **Rejected: the repository's `owner/name`.** It changes on rename and transfer, and the old
   name can be taken by someone else.
6. **Rejected: identity only inside the DX example.** Every transport has the same question, so it
   belongs where parents read sources.

## More Information

**Status:** ✅ Built: `crates/seikika-identity`, `portal.identity`, `reportSources.<key>.publisher`,
`federation.identityProviders`, `seikika identity`. GitLab's claims are written from its
documentation and not yet checked against a live instance.

**Where:** [design/portal-identity.md](../design/portal-identity.md),
[design/federated-storage.md](../design/federated-storage.md), [questions.md](../questions.md) (Q23)
