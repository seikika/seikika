---
date: 2026-12-07
---

# Identity and federation security audit

**Context:** [portal-identity.md](../design/portal-identity.md),
[federated-storage.md](../design/federated-storage.md),
[federated-actions.md](../design/federated-actions.md),
[federation-threat-model.md](../design/federation-threat-model.md),
D01M98P6QRFA027AG7C9RZTGEXR, D01M98P6QSRGD4PP6727QGPHFPX. The audit started at commit ddcc7a0,
after the switch to `jsonwebtoken` 12.

**Conclusion.** The token verification is sound: `jsonwebtoken` 12.0.0 with the algorithm fixed
to RS256, `kid` required, `crit` refused, `iss`, `aud` and `exp` required and checked, `nbf`
checked, and keys only from the issuer's own discovery document over HTTPS. That release already
refuses a malformed `exp` or `nbf` rather than skipping it. Five defects were confirmed with a
failing test and fixed. The most serious sent a GitLab token to whichever host GitLab redirected
to. The others let a slow or hostile identity provider stall a served parent, hand the server's
own credentials to a provider, or exhaust memory. The design limit stays: a pin compares what the
publisher says about itself. Until a verifier checks evidence, anyone who can write a source's
bytes can stamp any publisher. A pin on a built-in scheme (`github:`, `gitlab:`) cannot require
evidence today.

## Confirmed and fixed

Each fix has a test that failed before it.

| Severity | Finding | Where | Test | Commit |
|---|---|---|---|---|
| Medium | The forge and CI drivers sent GitLab tokens as `PRIVATE-TOKEN` through a client that followed every redirect. reqwest drops `Authorization` on a cross-host redirect, but not a custom header, so the token went to the redirect target, which included GitLab's object storage for job artifacts (`collect`) and any host for `whoami` with an approver's identity token. The test's second server received `private-token: glpat-…` | `seikika-exec/src/http.rs` | `http::tests::a_gitlab_token_follows_a_redirect_only_within_the_forge` | 49121ac |
| Medium | A served parent settled each read under the write lock of every source, and settling ran the publisher check. A command provider's `verify` could run for 60 s per source, so every report read waited, and a tokio worker blocked on the program. The read now takes the lock after the check | `seikika-api/src/report/publications.rs` (`refresh`) | `publications::tests::a_slow_identity_provider_does_not_hold_up_the_portals_reads` | 5ad871f |
| Medium | `federation.identityProviders.<name>.env` could list `DATABASE_URL`, `SEIKIKA_*`, `OPENFGA_*` or libpq's variables, and a served parent passed them to `verify`, a program that parses bytes a child wrote. Command sources already refuse these (threat model F3). Validation now refuses them (`identity.env`), and the server drops them | `seikika-model/src/validate.rs`, `seikika-api/src/identity.rs` | `failing/identity-provider-servers-credential.yaml`, `identity::tests::a_command_provider_is_never_handed_the_servers_own_credentials` | 8342733 |
| Low | A command provider's output was waited on until it closed, not until the program exited: `sleep 30 &` held the caller for as long as that process lived, whatever the deadline. Providers now run in their own process group, killed on exit or timeout | `seikika-identity/src/command.rs` | `a_command_provider_is_not_waited_on_for_what_it_left_running` | ec5f6f3 |
| Low | `get_json` read the issuer's whole answer before checking the 1 MiB limit, so an endless answer grew memory until the 20 s timeout. `http://[::1]/` without a port was not treated as loopback | `seikika-identity/src/jwt.rs` | `an_answer_without_end_is_cut_off_at_the_limit` | ec5f6f3 |

The DX fitting now passes `sslrootcert` from its connection string to psql, so
`?sslmode=verify-full&sslrootcert=system` works, and the README says to use it. Its default,
`require`, encrypts but accepts any certificate.

## Checked and sound

| Area | What was checked |
|---|---|
| RFC 8725 §3.1, §3.9 | Algorithm fixed by the verifier, never taken from the token; `alg: none` and HS256 tokens refused (existing tests); the audience is `seikika` unless the manifest names another |
| Key selection | Only an RSA key with the token's `kid`, `use` absent or `sig`, `alg` absent or `RS256`. Unreadable keys are skipped |
| Discovery | `issuer` in the document must equal the expected issuer (OpenID Connect Discovery §4.3); `jwks_uri` on the issuer's host; HTTPS only, except to loopback, which also bypasses the proxy; redirects not followed; 20 s timeout |
| Token handling | The token is never stored, printed or put in an error; neither is the Actions request bearer |
| GitHub claims | Identity from `repository_id`; a contradicting `GITHUB_REPOSITORY_ID` refuses; a fork's pull request has no `id-token` and carries `refs/pull/<n>/merge`; `workflow` from `workflow_ref`, splitting at the last `@`, so a ref containing `@` fails a pin rather than passing one |
| GitLab claims | Identity from `job_project_id`; a fork's merge request run in the project drops `ref`, `workflow` and `protected` (research log of the same date) |
| Grants | Ed25519 through aws-lc-rs, the statement bound to run, action, version, entity, inputs, effects hash, requester and a 600 s expiry; single use by a digest of the decoded statement |
| Schema-contract SQL | Schema, ledger and relation names are unquoted identifiers checked by `identifier`; the contract name is `[a-z0-9._-]`; literals use `''` |
| DX SQL | Values reach psql as `:'var'` (quoted) or integers the script computed; files through `\copy` from a temporary directory |

## Open, described rather than fixed

| Severity | Finding | Recommendation |
|---|---|---|
| Design (high for security claims) | Pins compare self-asserted claims. `via` cannot be pinned, so a `github-environment` claim passes the same pin as `github-oidc`, and every pinned attribute is the publisher's word | Say so (portal-identity.md §7). Security needs evidence or a writer that is not the team (the DX proxy below) |
| Design | `evidence: required` needs a command provider of the pin's own scheme, and the schema forbids naming one `github`, `gitlab` or `declared`. A GitHub artifact attestation (§5) therefore cannot back a `github:` pin | Let a pin name its verifier (`publisher.verifier: <provider>`), separate from the identity's scheme |
| Design | `evidence: optional` with a verifier accepts a publication without evidence, so an attacker strips it | Document; recommend `required` wherever a verifier exists |
| Medium (known, T19) | A grant names no child. Two children that pin one parent's key, offer one action at one version (a shared package), and preview the same entity, inputs and effects accept each other's grant within its 600 s; each child's ledger of spent grants is its own | Add the child's key to the grant, as the threat model plans |
| Medium | `seikika run --identity-token-file` sends the approver's own token to the `api` the checkout's manifest names, over plain HTTP if it says so. A checkout of a repository the approver does not control can collect it | Require HTTPS (or loopback) for an identity forge's API, and warn when its host differs from the forge's `url` |
| Low | Approvers are named by forge login (`user:<login>`), which a forge can give to someone else after a rename or deletion. Portal identities use numeric ids for this reason | Record the forge's user id beside the login, and compare it |
| Low | At startup `remember` re-verifies each remembered publication under the sources' lock while the server already answers | Check outside the lock, as `refresh` now does |
| Low | `seikika contract`'s `redact` finds the password at the URL's first `@` and in its encoded form, while sqlx and libpq read the last `@` and decode it | Parse the URL; redact both forms |
| Low | `Claim.attributes` must all be strings, so a newer publisher adding a non-string attribute makes older parents refuse it, against the tolerant-reader rule | Skip non-string attributes |
| Info | `seikika-identity::jwt::get_json` and `seikika-exec::http::block` each build a runtime on a thread for one request | Share one blocking HTTP helper when a crate both can depend on exists |

## For the DX identity proxy

A proxy that alone holds the DX write credential and takes the teams' OIDC tokens turns these
claims from safety into security, if it:

- verifies tokens as `jwt.rs` does (fixed RS256, `kid`, discovery from a configured issuer, not
  one the token names) and requires an audience that is the proxy's own, so a token minted for
  another service is not accepted;
- derives the row key from the token's `repository_id` or `job_project_id` and never from the
  report, and refuses a report whose `publication.publisher` differs;
- enforces the pins itself (`ref`, `workflow`, `event: push`) from configuration, since a fork's
  pull request or `pull_request_target` can hold a valid token for the base repository;
- treats replay within a token's lifetime as possible: GitHub's tokens live for about an hour, and
  the same token may be presented twice. Key writes by `(publisher, run, attempt)` so a replay
  rewrites the same row, or record the `jti`;
- limits body size and time before parsing, logs no token, and gives its own credential the
  smallest scope DX allows.

## Sources

- RFC 8725 (§2.1, §3.1, §3.9), RFC 7515 §4.1.11, RFC 7519 §4.1, OpenID Connect Discovery 1.0 §4.3.
- `jsonwebtoken` 12.0.0 source (`validation.rs`: required claims, malformed `exp`/`nbf`
  refused); reqwest 0.13.5 source (`redirect.rs`, `remove_sensitive_headers`: `Authorization`,
  `Cookie`, `Proxy-Authorization`, `WWW-Authenticate` only).
- GitLab REST API authentication (`doc/api/rest/authentication.md` in gitlab-org/gitlab): the
  `PRIVATE-TOKEN` header; job artifact downloads redirect to object storage unless proxied
  (`doc/administration/object_storage.md`, `proxy_download`). Read from source, not run here.
- libpq `sslmode` (`require` does not verify the certificate unless a root certificate file
  exists) and `sslrootcert=system` (PostgreSQL 16).
