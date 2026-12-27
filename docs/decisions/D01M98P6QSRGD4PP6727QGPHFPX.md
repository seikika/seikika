---
id: D01M98P6QSRGD4PP6727QGPHFPX
decided: 2026-12-07T16:44:04Z
---

# Forge tokens are verified when a claim is made and never stored; evidence is optional

## Decision Outcome

**A built-in provider that can get a forge OIDC token verifies it when it makes the claim (RS256,
the issuer's keys from OpenID discovery, the exact issuer and audience) and then drops it. No
token is written into a report or a store. A claim without evidence gives safety, not security:
it stops one portal being read as another by mistake, and anyone who can write a publication can
still forge one. Evidence that a reader can check, such as a signature over the report, is
optional and comes from a provider that can verify it, today a command provider. A source may
require it (`publisher.evidence: required`).**

1. **A stored token is a bearer credential.** An OIDC token from GitHub Actions is valid for
   minutes to hours, and any service that checks only its issuer and subject would accept it.
   Binding its audience to the report's digest narrows that but does not remove it. The earlier
   DX example stored such tokens in a column; this replaces it.
2. **A token without its payload cannot be verified.** A detached JWS omits the payload only when
   the verifier can rebuild it. A forge's claims are serialized by the forge, so storing a token's
   header and signature alone verifies nothing. The sound form of that idea is a signature over
   the report's digest by a key bound to the workload, as Sigstore issues: the certificate and
   signature can be stored, and neither is a credential.
3. **Verifying at claim time still has value.** A report built outside the forge's CI, or with
   variables copied from it, fails to claim when a token is in reach, instead of quietly
   publishing under someone else's name.
4. **Rejected: store the token for readers to verify.** See 1.
5. **Rejected: make signatures mandatory now.** Artifact attestations for private repositories
   need GitHub Enterprise Cloud, and public Sigstore logs publish repository names. A team should
   be able to adopt identity before it adopts signing.

## More Information

**Status:** ✅ Built for the claim and the evidence slot. No first-party signing provider yet; a
Sigstore or `gh attestation verify` command provider is the intended first.

**Where:** [design/portal-identity.md](../design/portal-identity.md),
`crates/seikika-identity/src/command.rs`, [examples/dx-federation](../../examples/dx-federation/README.md)
