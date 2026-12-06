---
date: 2026-11-21
commit: 646ed66977
---

# OpenFGA wrong denials

**Context:** the A11 and A3 flake

**Root cause: the tuple view labelled the wildcard `user:*` as `user_type = 'user'`.** OpenFGA 1.22.1 labels a wildcard `userset` (`pkg/tuple/tuple.go` `GetUserTypeFromUser`, called by its Postgres write path in `pkg/storage/sqlcommon/sqlcommon.go`). `ReadUserTuple` and `ReadUsersetTuples` filter on `user_type`; `ReadStartingWithUser` doesn't (`pkg/storage/postgres/postgres.go`). The reference model's `can_view` is `viewer from portal`, and `viewer: [user:*]`, so every view check rests on that one row. Whether a check denies depends on which read path OpenFGA takes, and it learns over the run which path to favour. A/B on one server, 200 direct checks per (user, consistency) arm: current view 10, 65, 105 and 153 of 200 denied; wildcard-fixed view **0 of 800**; current view again 198–200 of 200. That also explains the earlier controls: OpenFGA's Write API and its memory store set or need no `user_type`, so they never failed, while a table copy of the view kept the bad value. The suspected check cache was ruled out by the source: every check and iterator cache defaults to off in 1.22.1 (`pkg/server/config/config.go`), and Seikika enables none. **Fix:** `user_type` is `userset` for `#` usersets, `*` and `type:*`. M3 now asserts it for every row (step 9), and M3 and M4 passed three runs each. The recommendation to replace the view with Write-API sync is withdrawn: the view's design holds, and only one of its columns was wrong. **Leaked co-processes:** `serve` handled only Ctrl-C, so SIGTERM (scripts, CI, containers) left OpenFGA running. It now shuts down on SIGTERM too, dropping the child, which `kill_on_drop` kills. M3 step 10 checks it, and fails on the old code. SIGKILL still leaks the child: the usual Linux fix, `PR_SET_PDEATHSIG` in `pre_exec`, needs `unsafe`, which the workspace forbids
