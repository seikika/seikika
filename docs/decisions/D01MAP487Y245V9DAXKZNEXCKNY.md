---
id: D01MAP487Y245V9DAXKZNEXCKNY
decided: 2026-12-25T08:14:35Z
---

# The server signs people in with an OpenID provider

## Context and Problem Statement

This is about the box: how a served portal learns who is at the browser. It builds the "OIDC
(built-in)" row of [authorization.md](../authorization.md) §4.9. It was made in a coding session and
awaits the owner's review in the pull request.

**Problem.** People could reach a shared portal in a browser only through an identity-aware proxy.
Backstage ships sign-in with common providers, so a team without a proxy could adopt Backstage and
not Seikika.

## Decision Outcome

**Decision.** `SEIKIKA_AUTH_MODE=oidc` with `SEIKIKA_OIDC_CLIENT_ID` turns on the authorization-code
flow with PKCE against one provider. A proxy stays the recommended setup where a team has one.

| Question | Answer |
|---|---|
| Which library? | `oauth2` 5 builds the request and exchanges the code. `jsonwebtoken`, already used for bearer tokens, verifies the ID token |
| Why not `openidconnect`? | It requires the `rsa` crate, which has an open timing advisory (RUSTSEC-2023-0071, cited from memory: the advisory database was not reachable from the session). We need only the checks of OpenID Connect Core §3.1.3.7, and each has a negative test |
| What does the browser hold? | An opaque random token in a `__Host-` cookie, `HttpOnly` and `SameSite=Strict`. Postgres keeps its hash. The provider's tokens are dropped once the person is known |
| Why not a signed cookie? | Signing out could not end a copied one |
| What protects changes? | A CSRF token derived one way from the session, in a header, and the `Origin` header when the browser sends one |
| Who gets a session? | Only a person who matches exactly one catalog `User`, as for bearer tokens |
| Does a session count as a person for approvals? | Yes, like a proxy sign-in (D57) |

## Consequences

**Cost.** `oauth2` 5 needs `sha2` 0.10 while our own crates use 0.11, so the build compiles both.
The waiver in `.seikika/waivers.yaml` lapses when the crate's dependencies change.

**Limits.** One provider per portal. Signing out ends Seikika's session, not the provider's. There is
no back-channel logout and no idle timeout. Without Postgres, sessions live in one process.

## Confirmation

**Evidence.** `crates/seikika-api/tests/signin.rs` attacks the flow through a provider that lies, and
[the browser rehearsal](../../experiments/browser-sign-in/README.md) runs it in Chromium against a
certified provider with two replicas. The [design](../design/browser-sign-in.md) lists each threat
with the check that covers it.

**Owner and reopening.** The maintainers own this. Reopen it when a portal needs two providers, when
an organization needs the provider to end sessions, or when `openidconnect` no longer needs `rsa`.
