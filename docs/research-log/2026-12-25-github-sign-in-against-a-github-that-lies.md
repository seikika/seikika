---
date: 2026-12-25
---

# GitHub sign-in against a GitHub that lies

**Question.** Does sign-in with GitHub accounts let in only the person the catalog names, and does an id
moved from Backstage match?

**Setup.** `cargo test` with a local server in GitHub's place, and `seikika test` on the Backstage
package. The protocol comes from GitHub's documentation and Backstage's 1.58.0 source.

| Check | Result |
|---|---|
| `cargo test -p seikika-api --test signin_github` | 4 passed: 11 lying answers, 10 accounts the catalog does not name once, and the controls |
| `seikika test packages/backstage/tests` | 13 passed, including a connector that claims to be the trusted one |
| `seikika serve` in `github` mode | Redirects to `github.com/login/oauth/authorize` with PKCE and no scope, and refuses to start without a secret |
| Seven guards removed one at a time (account type, error with status 200, one user per id, whole-id match, issuer, node id's characters, connector name) | A test failed each time |

**Found on the way.** An independent read of the first draft found two mistakes that its tests had
missed, because their fixtures were written by hand:

- Backstage's `github.com/user-id` holds GitHub's GraphQL node id (`fullProfile.nodeId` in the resolver,
  `item.id` from GraphQL in the import). The draft took it for the number, so nobody moved from
  Backstage could have signed in.
- The draft trusted `record.deployment`, which a remote connector writes. Map rules can now read
  `connector`, the entry whose token delivered the record.

**Limits.** No run reached GitHub.com's sign-in: the session's network does not allow it, and no app was
registered. Try it with a real app before relying on it. Whether GitHub sends `iss` today is unknown,
so both cases are tested.
