---
id: D01M9967ZPJWQQEPY3VJF7V0X95
decided: 2026-12-07T21:24:00Z
---

# A publisher pin names how its claim was made and which provider verifies its evidence

## Decision Outcome

**A source's publisher pin (`federation.reportSources.<key>.publisher`) may list `via`, the ways
the claim may have been established, such as `[github-oidc]`. A claim made another way is
refused like an attribute that differs. The pin may also name its `verifier`, a provider in
`federation.identityProviders`, apart from the identity's scheme, so `evidence: required` on a
`github:` or `gitlab:` pin can be backed by a command provider such as a wrapper of
`gh attestation verify`. Without `verifier`, the verifier is still the provider named like the
scheme. `seikika validate` refuses a `verifier` that is not declared, and warns
(`identity.evidence-optional`) when a pin has a verifier but evidence stays optional. A reader
skips publisher attributes that are not strings. This is about the box: the pin decides what a
parent accepts, and the verifier stays a tool that works on its own.**

1. **`via` says how much a claim is worth.** `github-oidc` means the forge's token was verified
   when the claim was made; `github-environment` means the claim was read from CI variables,
   which anyone running the build can set. Before this, both passed the same pin
   ([audit](../research-log/2026-12-07-identity-and-federation-security-audit.md)).
2. **Evidence is a different question from identity.** A GitHub artifact attestation proves a
   `github:` identity, but the schema forbids a command provider named `github`, so a `github:`
   pin could not require evidence (D01M98P6QSRGD4PP6727QGPHFPX). Naming the verifier separates
   who published from who checks it.
3. **Optional evidence stops no attacker.** Whoever can write a source can remove its evidence,
   and `optional` accepts the result. A refusal would break every pin that adopts a verifier
   before its children sign, so validation warns instead.
4. **A newer publisher must not break an older parent.** `Claim.attributes` were read as strings
   only, so one non-string attribute refused the whole publication. Readers skip them; writers
   still write strings.
5. **Rejected: let `identityProviders` override `github` or `gitlab`.** It would replace the
   claim side too, and the built-in adapters verify forge tokens a command could not.
6. **Rejected: refuse `evidence: optional` when a verifier exists.** See 3.

## More Information

**Status:** ✅ Built: `PublisherPin.via` and `.verifier`, `seikika_identity::Pin::via`, the
`identity.evidence-optional` warning, tolerant attribute reading. No first-party attestation
verifier yet.

**Where:** [research log](../research-log/2026-12-07-fixing-the-identity-and-federation-audits-open-findings.md),
[design/portal-identity.md](../design/portal-identity.md) §4 and §7,
`crates/seikika-identity/src/lib.rs`, `crates/seikika-api/src/identity.rs`,
`crates/seikika-model/src/validate.rs`
