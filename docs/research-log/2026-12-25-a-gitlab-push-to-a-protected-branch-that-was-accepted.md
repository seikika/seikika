---
date: 2026-12-25
---

# A GitLab push to a protected branch that was accepted

**GitLab accepted a push that its own rule forbade. Seikika recorded what happened.** The acceptance
script replaced the rule in a way that can leave GitLab with an outdated cached answer.

Step 5 of `scripts/gitlab-acceptance.sh` failed once in CI, on pull request 840. The step stops
everybody from pushing to `main`, and expects a run that pushes there to fail. The run succeeded, and
its record named a commit that was on `main`. The other 32 finished runs of the job that I looked at
had passed.

## Cause

GitLab keeps "is this branch protected?" in Redis for a day. Saving or deleting a rule clears the
answer. A read works it out from the database and stores it in a separate step
([`CacheService#fetch`](https://gitlab.com/gitlab-org/gitlab/-/blob/v19.6.1-ee/app/services/protected_branches/cache_service.rb)).
The script deleted the rule and then created a stricter one. A read that starts between the two calls
can store "not protected" after the second call has cleared the answer. GitLab then skips the rule
([`UserAccess#can_push_to_branch?`](https://gitlab.com/gitlab-org/gitlab/-/blob/v19.6.1-ee/lib/gitlab/user_access.rb)).

## Checked on GitLab CE 19.6.1

I used `scripts/gitlab/harness.sh`, plain `git push` as an administrator, and no Seikika. Each trial
deleted the rule, created one that lets nobody push, waited three seconds and pushed. The API showed
the new rule in every trial.

| Trials | Reads of the branch during the change | Push accepted | GitLab reported `protected: false` |
|---|---|---|---|
| 15 | None | 0 | 0 |
| 30 | 3 loops in parallel | 15 | The same 15 |

The script now asks GitLab whether `main` is protected, and saves the rule again if it is not, which
clears the answer. With the same parallel reads, GitLab refused 30 of 30 pushes. In 4 of them the
script had to save the rule again. The whole acceptance script then passed once.

## Limits

I did not see which read caused the failure in CI. The script makes none between the two calls, so
it would be one of GitLab's own background jobs. That part is inferred.

Anybody who replaces a rule on a busy GitLab project this way can meet the same fault, with or without
Seikika. `GET /projects/:id/repository/branches/:branch` shows the answer GitLab uses.
