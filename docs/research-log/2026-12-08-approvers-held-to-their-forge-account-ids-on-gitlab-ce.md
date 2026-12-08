---
date: 2026-12-08
---

# Approvers held to their forge account ids, on GitLab CE

**Conclusion: a forge's `users` map holds identity tokens to the listed account ids, against a
real GitLab CE 19.6.1.** An approver the map does not list is refused, so is one listed with
another account's id, and the approval lands once the right id is listed
([D01M99EFBG434RA3HMJ1AD7FASG](../decisions/D01M99EFBG434RA3HMJ1AD7FASG.md)). This also
verifies, for GitLab, the earlier unverified note that `GET /user` returns a numeric `id`
beside the username: the approval matched the id the admin API reported for that user.

## What was run

| Check | Where | Result |
|---|---|---|
| Listed login, matching id; listed login, other id; unlisted login; empty map | `seikika-exec` `http::tests::a_listed_login_must_be_the_account_listed_for_it`, a GitHub-shaped `GET /user` stand-in on loopback | Passed |
| An identity forge without `users` warns; with `users` does not; a login as an id fails the schema | `seikika-model` passing and failing manifest fixtures | Passed |
| Step 9 of `scripts/gitlab-acceptance.sh`: dave requests with his token; erin's token is refused while only dave is listed (`not among`), and while erin is listed with dave's id (`may have passed to someone else`); listed with her own id, she approves and the change lands | GitLab CE 19.6.1 and GitLab Runner 19.6.1 in Docker (`scripts/gitlab/harness.sh`), on loopback | `GitLab acceptance: all checks passed` |

The script's `FAIL: line N exited C` lines on stderr come from its `ERR` trap echoing commands
that are expected to fail inside `set +e`; the run's exit status was 0.

## Not verified

- GitHub's `GET /user` `id` field: taken from GitHub's REST reference, not read against
  github.com in this session. The stand-in returns that shape.
- A served portal: its sign-in comes from the identity provider (proxy or OIDC), not the forge,
  and is not held to `users`.

## Sources

- `scripts/gitlab-acceptance.sh` step 9 and `scripts/gitlab/harness.sh` in this repository.
- GitLab REST API, `GET /user` and `GET /users?username=`: `id` and `username`, observed here.
- GitHub REST API reference, "Get the authenticated user": `login` and `id` (secondary, not
  fetched in this session).
