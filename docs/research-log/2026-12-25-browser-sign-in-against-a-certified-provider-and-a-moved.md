---
date: 2026-12-25
---

# Browser sign-in against a certified provider and a moved permission policy

**Question.** Does browser sign-in hold up in a real browser against a provider we did not write, and
does a moved Backstage permission policy hide what Backstage hid?

**Setup.** A locally built `seikika serve`, Chromium, `oidc-provider` 9.16.3, PostgreSQL 16, OpenFGA
and Node 22. The portals are `examples/reference-portal` and
[examples/backstage-permissions](../../examples/backstage-permissions/README.md).

| Check | Result |
|---|---|
| `experiments/browser-sign-in/run.sh` | 14 of 14 passed with two replicas behind TLS |
| `cargo test -p seikika-api --test signin` | 13 passed. Each forged or replayed answer signs nobody in |
| `seikika test examples/backstage-permissions` | 25 of 25 decisions and 3 of 3 lists match |
| `cargo test -p seikika-api --test backstage_permissions` | 3 passed, after the fixes below |
| Eight guards removed one at a time (nonce, party, origin, CSRF, state, and three visibility filters) | A test failed each time |

**Found on the way.**

- Another site could make the browser drop its cookies through the sign-out route, although the
  session stayed. The route now changes nothing for a request that carries no session.
- Action lists, refreshes, previews, command status and native writes named or confirmed entities the
  caller may not see. The [decision](../decisions/D01MAP487Z3MHQY5PH9FQQFGGWF.md) lists them.

**Limits.** No commercial identity provider was tried. `api.osv.dev` was blocked, so the advisory that
ruled out the `openidconnect` crate was not looked up. The Backstage side of the mapping comes from
its 1.58.0 source; no Backstage instance ran the policy.
