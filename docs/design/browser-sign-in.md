# Browser sign-in

*Status: built ([D01MAP487Y245V9DAXKZNEXCKNY](../decisions/D01MAP487Y245V9DAXKZNEXCKNY.md)). About the box.*

A served portal signs people in with one OpenID Connect provider, or with GitHub.com
([D01MAP987FEWP484WMBDM9Q7YC3](../decisions/D01MAP987FEWP484WMBDM9Q7YC3.md), §4), and keeps its own session. The
[operator guide](../../npm/site/src/content/docs/operators/browser-sign-in.md) covers the setup. This
page covers how it works, what it defends against, and what it leaves out.

## 1. The flow

| Step | Route | What happens |
|---|---|---|
| 1 | `GET /auth/login?return_to=` | Makes a state, a nonce and a PKCE verifier, puts them in a ten-minute cookie, and redirects to the provider. The server stores nothing |
| 2 | `GET /auth/callback` | Checks the state, then the issuer (RFC 9207), exchanges the code, verifies the ID token, finds the catalog `User`, stores a session and sets its cookies |
| 3 | Any request | The session cookie names the subject. The subject is matched to the catalog again on each request, so removing a person from the catalog locks them out |
| 4 | `POST /auth/logout` | Deletes the session on the server and clears the cookies |

The provider is contacted at the first sign-in. Its outage stops new sign-ins; it does not stop the
portal from starting or end live sessions.

## 2. Cookies

| Cookie | Holds | Attributes |
|---|---|---|
| `__Host-seikika-session` | 256 random bits | `Secure`, `HttpOnly`, `SameSite=Strict` |
| `__Host-seikika-csrf` | A one-way hash of the session token, which the page sends back in `x-seikika-csrf` | `Secure`, `SameSite=Strict`, readable by scripts |
| `__Host-seikika-signin` | The state, nonce, verifier and return address of one sign-in | `Secure`, `HttpOnly`, `SameSite=Lax`, because the provider's redirect comes from another site |

On a plain-HTTP loopback portal the names lose `__Host-` and the cookies lose `Secure`. Any other
plain-HTTP public URL is refused at startup.

## 3. Threats and checks

| Threat | Defence | Where it is tested |
|---|---|---|
| A sign-in answer planted in someone's browser | The state must match the flow cookie, and the browser drops the flow cookie after one answer | `signin.rs`, browser rehearsal |
| A stolen or replayed code | PKCE with S256 and the nonce in the ID token | `signin.rs` |
| A forged ID token | An allowlist of asymmetric algorithms, then signature, `iss`, `aud`, `azp`, `exp` and `nbf` | `signin.rs` |
| An unverified email that belongs to someone else | `email_verified` must be true when the provider sends it | `signin.rs` |
| A return address on another site | Only a path on the portal's own origin is kept | `signin.rs` |
| Another site changing something | `SameSite=Strict`, the CSRF header and the `Origin` check | `signin.rs`, browser rehearsal |
| A copied cookie after signing out | The session is deleted on the server, for every replica | Browser rehearsal |
| A leaked database | It holds hashes of session tokens, and a hash signs nobody in | `crates/seikika-authz/src/signin.rs` |
| A surface that reads a person's session | The forwarded request carries neither the cookie nor the CSRF header | `crates/seikika-api/src/surfaces.rs` |
| A setting changed after an incident | The stored hash covers the issuer, client and subject claim, so changing one ends every session | `crates/seikika-authz/src/signin.rs` |

## 4. GitHub.com

Nobody has signed in through GitHub.com itself yet ([integration evidence](./integration-evidence.md)).

GitHub's OAuth flow sends no ID token. `SEIKIKA_AUTH_MODE=github` keeps the routes, the cookies and
the sessions above and changes how the portal learns who signed in.

| Step | OpenID Connect | GitHub |
|---|---|---|
| Ask | `openid` and the configured scopes, with a nonce | No scope, and `allow_signup=false` |
| Tie the answer to this browser | State, PKCE and nonce | State and PKCE |
| Learn who it is | The signed ID token | The portal spends the code itself and reads `GET /user` with the token it gets |
| Match the catalog | `email`, or a login in another claim | `github-id:<number>` or `github-node-id:<node id>` in exactly one `User`'s `externalIds` |

| Threat | Defence | Where it is tested |
|---|---|---|
| Someone claims a username its owner gave up | Only GitHub's ids for the account count, which stay with it. No setting matches usernames | `signin_github.rs` |
| Two users hold one id, or one each of an account's two ids | Nobody is signed in | `signin_github.rs` |
| Another provider's answer | An `iss` in the callback must be `https://github.com/login/oauth`. GitHub has sent it at times and does not document it, so an answer without one passes | `signin_github.rs` |
| An error that looks like success | GitHub reports token errors with status 200. An `error` member refuses the sign-in, even beside a token | `signin_github.rs` |
| A bot's or an organization's account | The account's type must be `User` | `signin_github.rs` |
| A less trusted Backstage names its own account for someone, or its connector claims to be the trusted one | The Backstage package reads ids only from the connector entry `githubIds` names, and from none by default. A map rule's `connector` is the entry whose token delivered the record | `packages/backstage/tests` |
| A GitHub setting that would do nothing | The server refuses to start with one from the other mode | `crates/seikika-serve/src/server.rs` |

Whoever can write a `User`'s `externalIds` decides who signs in as them, as in `oidc`
mode whoever can write their `email` or login does. The access token is dropped at once and not
revoked. It carries whatever the person granted the app before, so the guide asks for an app that nothing
else uses.

GitHub documents the number and the GraphQL node id as two names for an account. The guide asks for the
number, which has kept one format. The node id is accepted because Backstage's organization import and its
sign-in resolver use it. GitHub has changed that id's format once, and an old one then matches nobody.

## 5. Limits

- One provider for each portal. GitHub Enterprise Server is not supported, because its account ids
  could equal GitHub.com's.
- GitHub sign-in proves an account and nothing about employment. The portal does not ask for
  organization membership, which would need the `read:org` scope. The catalog says who may enter.
- GitHub issues one person at most ten tokens an hour for one app, so an eleventh sign-in within an
  hour fails.
- Signing out does not sign the person out of the provider. The next sign-in may not ask for a password.
- The provider cannot end a session (back-channel logout). Removing the person from the catalog does,
  and so does deleting rows from `seikika.sessions`.
- A session ends at a fixed time. There is no idle timeout.
- Without Postgres, sessions live in one process, so a restart signs everyone out.

## 6. Third-party permission

| Tool | Use | Terms | Conclusion |
|---|---|---|---|
| `oauth2` 5.0 (Rust) | Linked into the server | MIT or Apache-2.0 | Permitted |
| GitHub.com's OAuth and REST API | Called by the operator's own registered app, one token and one read per sign-in | The operator accepts GitHub's terms when registering the app | Permitted: signing people in is the documented use |
| `oidc-provider` 9.16 (Node) | Runs in the rehearsal only; not distributed | MIT | Permitted |

Reviewed in the coding session of 2026-12-25 from each package's licence files.

## Sources

- [OpenID Connect Core 1.0](https://openid.net/specs/openid-connect-core-1_0.html) §3.1.3.7 and §5.3.2,
  and [Discovery 1.0](https://openid.net/specs/openid-connect-discovery-1_0.html) §3
- [RFC 7636](https://www.rfc-editor.org/rfc/rfc7636) (PKCE),
  [RFC 9207](https://www.rfc-editor.org/rfc/rfc9207) (issuer in the answer) and
  [RFC 9700](https://www.rfc-editor.org/rfc/rfc9700) (OAuth security practice)
- GitHub: [authorizing OAuth apps](https://docs.github.com/en/apps/oauth-apps/building-oauth-apps/authorizing-oauth-apps),
  [use the `id` of the user](https://docs.github.com/en/apps/creating-github-apps/about-creating-github-apps/best-practices-for-creating-a-github-app)
  and [username changes](https://docs.github.com/en/account-and-profile/concepts/username-changes)
- [What GitHub sends as `iss`](https://github.com/langfuse/langfuse/issues/13091) (secondary: users'
  reports of a rollout in April 2026 that was rolled back)
- [Backstage's GitHub resolvers](https://backstage.io/docs/auth/github/provider), and in its 1.58.0 source
  [the resolver](https://github.com/backstage/backstage/blob/v1.58.0/plugins/auth-backend-module-github-provider/src/resolvers.ts)
  and [the import](https://github.com/backstage/backstage/blob/v1.58.0/plugins/catalog-backend-module-github/src/lib/defaultTransformers.ts)
- [GitHub's node id formats](https://docs.github.com/en/graphql/guides/migrating-graphql-global-node-ids)
- [oauth2 crate](https://github.com/ramosbugs/oauth2-rs)
