# Browser sign-in

*Status: built ([D01MAP487Y245V9DAXKZNEXCKNY](../decisions/D01MAP487Y245V9DAXKZNEXCKNY.md)). About the box.*

A served portal signs people in with one OpenID Connect provider and keeps its own session. The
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
| A sign-in answer planted in someone's browser | The state must match the flow cookie, and the flow cookie is used once | `signin.rs`, browser rehearsal |
| A stolen or replayed code | PKCE with S256 and the nonce in the ID token | `signin.rs` |
| A forged ID token | An allowlist of asymmetric algorithms, then signature, `iss`, `aud`, `azp`, `exp` and `nbf` | `signin.rs` |
| An unverified email that belongs to someone else | `email_verified` must be true when the provider sends it | `signin.rs` |
| A return address on another site | Only a path on the portal's own origin is kept | `signin.rs` |
| Another site changing something | `SameSite=Strict`, the CSRF header and the `Origin` check | `signin.rs`, browser rehearsal |
| A copied cookie after signing out | The session is deleted on the server, for every replica | Browser rehearsal |
| A leaked database | It holds hashes of session tokens, and a hash signs nobody in | `crates/seikika-authz/src/signin.rs` |
| A surface that reads a person's session | The forwarded request carries neither the cookie nor the CSRF header | `crates/seikika-api/src/surfaces.rs` |
| A setting changed after an incident | The stored hash covers the issuer, client and subject claim, so changing one ends every session | `crates/seikika-authz/src/signin.rs` |

## 4. Limits

- One provider for each portal, and it must speak OpenID Connect. GitHub.com sends people no ID token,
  so a team that signs in to Backstage with GitHub needs its identity provider, a broker such as Dex,
  or a proxy.
- Signing out does not sign the person out of the provider. The next sign-in may not ask for a password.
- The provider cannot end a session (back-channel logout). Removing the person from the catalog does,
  and so does deleting rows from `seikika.sessions`.
- A session ends at a fixed time. There is no idle timeout.
- Without Postgres, sessions live in one process, so a restart signs everyone out.

## 5. Third-party permission

| Tool | Use | Terms | Conclusion |
|---|---|---|---|
| `oauth2` 5.0 (Rust) | Linked into the server | MIT or Apache-2.0 | Permitted |
| `oidc-provider` 9.16 (Node) | Runs in the rehearsal only; not distributed | MIT | Permitted |

Reviewed in the coding session of 2026-12-25 from each package's licence files.

## Sources

- [OpenID Connect Core 1.0](https://openid.net/specs/openid-connect-core-1_0.html) §3.1.3.7 and §5.3.2,
  and [Discovery 1.0](https://openid.net/specs/openid-connect-discovery-1_0.html) §3
- [RFC 7636](https://www.rfc-editor.org/rfc/rfc7636) (PKCE),
  [RFC 9207](https://www.rfc-editor.org/rfc/rfc9207) (issuer in the answer) and
  [RFC 9700](https://www.rfc-editor.org/rfc/rfc9700) (OAuth security practice)
- [oauth2 crate](https://github.com/ramosbugs/oauth2-rs)
