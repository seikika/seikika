---
date: 2026-12-25
---

# Why the actions acceptance failed once beside other tests

`scripts/m5-acceptance.sh` failed once in step 9 with `KeyError: 'id'` while `m4-acceptance.sh` ran
beside it, then passed 13 times. The question was whether several instances could run an action twice
or lose one.

**What failed.** The script requested a run and read `id` from the reply without checking for an error.
The reply was not kept, so its text is an inference. Of the replies the step can get, only one that
refuses the request has no `id`.

**What the server answered under load.** I repeated that step in a loop, with four to six loops at once
on 4 CPUs.

| Build | Condition | Result |
|---|---|---|
| Before the fix | About 170 requests and approvals | 3 refused with 503 `snapshot-not-ready` |
| 0.17.0 release | Catalog read again about twice a second | 1 refused with the same 503 in 22 rounds |
| After the fix | Catalog read again about twice a second | 0 refused or failed in 112 rounds |

The server compared the snapshot a request started on with the current one just before it admitted the
run, and refused when another had been published. It did so before it saved or started anything, so
the guarantee held. Release 0.17.0 has the same check, so the fault is older than shared connector
control.

**What the load found besides.**

- A run in a child's clone failed with `ambiguous argument 'FETCH_HEAD'` when the federation connector
  fetched the same clone. This failed 5 of about 54 runs. Both now take a lock on the clone.
- An approval sent just after a leader died could fail its run as `preview_stale`. The next leader's
  connector had not registered, so its effects were missing from the comparison. The approval now
  answers 503 `connector-unavailable` and is not recorded.
- `program | grep -q` under `pipefail` fails when `grep` finds its match and closes the pipe before the
  program ends. The script now reads each reply first.

**With instances killed.** `connector-ha-acceptance.py` has a new check. Six people request and approve
runs on three instances while the catalog is published about three times a second and two leaders are
killed. On the final build it passed 16 of 16 times, four at once, with 836 runs. No run took effect
twice, no run was lost, and three were cut off by a kill and reported with their effect unknown.

**Limits.** With a publication every 0.3 s, about 0.5% of plain entity reads on three instances still
answered 503 `snapshot-not-ready`. A request that eight publications in a row overtake is refused the
same way. Clients should retry both.
