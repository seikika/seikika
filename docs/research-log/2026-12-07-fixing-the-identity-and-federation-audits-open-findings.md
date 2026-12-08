---
date: 2026-12-07
---

# Fixing the identity and federation audit's open findings

**Context:** the "Open, described rather than fixed" table of the
[identity and federation security audit](./2026-12-07-identity-and-federation-security-audit.md)
of the same date, [portal-identity.md](../design/portal-identity.md) §7,
[federation-threat-model.md](../design/federation-threat-model.md) T19 and §6–§7,
D01M9967ZPJWQQEPY3VJF7V0X95, D01M99680QC7N3B29V16ZYKJJY8.

**Conclusion.** Six of the audit's nine open findings are fixed, each with a test that was run
against the code before its fix and failed as shown below. A seventh, `redact`, was already
fixed when `seikika-dx` moved it into `seikika-store`; a regression test now holds it. Two
remain open, by choice: a grant names its child by `portal.name`, which a child chooses, and
approvers are still keyed by forge login. Both need a protocol decision, described in the
threat model's §7. Evidence can now back a `github:` pin, but nothing first-party verifies it
yet, so pins on built-in schemes are still safety, not security, until an operator adds a
verifier.

## The open table, now

| Severity | Finding | Status | Test | Red, before the fix |
|---|---|---|---|---|
| Design | `via` cannot be pinned | Fixed: `publisher.via` lists accepted values; another is refused like an attribute (D01M9967ZPJWQQEPY3VJF7V0X95) | `seikika-identity` `tests::a_pin_on_via_refuses_a_claim_established_another_way`; `publications::tests::a_pin_names_its_verifier_apart_from_the_identitys_scheme`; fixtures `failing/identity-via-not-a-name.yaml`, `passing/identity-pin-names-its-verifier.yaml` | The pin accepted a `github-environment` claim (`check` returned `Ok`) |
| Design | `evidence: required` needs a command provider of the pin's own scheme | Fixed: `publisher.verifier` names a provider in `federation.identityProviders`; validation refuses an undeclared one (`xref.identity`) | `publications::tests::a_pin_names_its_verifier_apart_from_the_identitys_scheme`; `failing/identity-verifier-not-declared.yaml` | `deny_unknown_fields` refused `verifier`: the manifest would not load |
| Design | `evidence: optional` with a verifier is strippable | Warned: `seikika validate` reports `identity.evidence-optional` | `failing_manifests::every_valid_variant_validates_with_exactly_its_warnings` with `passing/identity-optional-evidence-with-a-verifier.yaml` | No warning existed |
| Medium (T19) | A grant names no child | Narrowed: the grant names the child's `portal.name`; a sibling refuses it (D01M99680QC7N3B29V16ZYKJJY8). Children with the same name still accept each other's | `federation_threats::a_grant_for_one_child_is_refused_by_its_sibling`; `grant::tests::a_grant_reads_with_and_without_the_child_it_names` | `gamma's grant ran delta's action`: `delta/ran.log` was written |
| Medium | `--identity-token-file` sends the token to the `api` the checkout names, over HTTP if it says so | Fixed: HTTPS or loopback only, and only the forge's own host or its `api.` subdomain; refused before any request | `seikika-exec` `http::tests::an_identity_token_goes_only_to_its_forges_own_api_over_https` | `github named no user for the token`: the token reached the collecting server, which answered |
| Low | Approvers are keyed by login | Open: needs a decision (threat model §7) | | |
| Low | `remember` re-verifies under the sources' lock | Fixed: restored and staged publications are checked before the lock, as `refresh` does (`precheck`) | `publications::tests::a_slow_identity_provider_does_not_hold_up_reads_while_remembering` | `reads of the portal wait on the identity provider while it remembers` |
| Low | `redact` reads the first `@` and misses the encoded form | Already fixed in 1818e5d (`seikika-store/src/schema_contract/redact.rs` takes the last `@` and both forms) | `redact_tests::redacts_decoded_names_and_query_credentials_but_not_parts_of_words` (now with a raw `@` in the password) | Not re-run: the audit-time `redact` in `seikika-cli/src/contract.rs` split at the first `@`, so it would have masked only `p` of `p@ss@w0rd` |
| Low | Non-string `Claim.attributes` refuse the publication | Fixed: a reader skips them; a claim still writes strings | `seikika-identity` `tests::a_publisher_attribute_that_is_not_a_string_is_skipped` | `the publisher block is malformed: invalid type: sequence, expected a string` |
| Info | Two crates each build a runtime per request | Unchanged | | |

## How each red was produced

- **Identity token, `remember`, the grant:** the test was written, then the fix was removed (the
  token check, the pre-lock check, the child-side comparison) and the test run, then restored.
- **Claim attributes and `via`:** the audit-time `lib.rs` with only a `via` field added to `Pin`,
  so the new tests compiled.
- The grant test needed both children to act on one shared entity. A `kind: Portal` action
  targets `portal:<name>`, which the grant already binds, so T19 applies only to actions on
  other entities.

## Checks run

| Command | Result |
|---|---|
| `cargo test --locked -p seikika-identity -p seikika-model -p seikika-exec -p seikika-store` | Passed |
| `cargo test --locked -p seikika-api --lib` | Passed |
| `cargo test --locked -p seikika-cli --test federation_threats` | 3 passed |
| `scripts/m5-acceptance.sh` | All checks passed on the second run; step 7 shows the parent's signed grant, now naming `gamma`, accepted by `gamma`. The first run failed in step 7's race probe with `confirm-token-required`, which does not touch grants |

`scripts/gitlab-acceptance.sh` was not run (it needs Docker and GitLab CE). Its forge is
`http://127.0.0.1:<port>`, which the identity-token check accepts as loopback.

## Approvers keyed by login: the size of the fix

GitHub's and GitLab's `GET /user` both return a numeric `id` beside the login (unverified here;
see Sources), so `whoami` could read it at no extra cost. The work is in where to keep and compare it:

| Option | Change | Compatibility |
|---|---|---|
| Trust on first use | A parent records `login → id` per forge in its state directory on first sight, and refuses an approval when the id changes | Backward compatible; protects only after the first approval, and a parent on an ephemeral runner forgets |
| Ids in the manifest | Approver entries or catalog Users carry the forge id (`user:ann` with `github: 1234`), and the approval compares it | Needs a model field and an id per approver; strongest, since the manifest's reviewers see it |
| Ids as principals | `user:github:1234` | Breaks every approver list and record |

None is small, so none is implemented here.

## Sources

- The audit's own sources (RFC 8725, `jsonwebtoken` 12.0.0, reqwest 0.13.5).
- GitHub REST `GET /user` and GitLab REST `GET /user` return a numeric `id` beside
  `login`/`username`. Unverified here: from the forges' REST references, not read or run in this
  session; the drivers in `seikika-exec/src/forge/` read only the login today.
