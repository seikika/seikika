---
date: 2026-12-25
---

# Several portal instances under traffic on Compose and Kubernetes

I ran [examples/high-availability](../../examples/high-availability/README.md) with three instances and
killed, stopped and replaced them while clients read one entity. The question was what a reader sees
and how long connector work pauses.

**Setup.** Debug binaries of this branch in an `ubuntu:24.04` image instead of the release image,
because no release has this change. OpenFGA 1.22.1, Postgres 16, HAProxy 3.2, Docker 29.10 and one
k3s v1.34.2 node in a container, on a machine with 4 CPUs. Four threads each read
`/v1/entities/component:payments` with 30 ms between reads. A fifth asked `/v1/connectors` for the
leader every 200 ms. A read failed if it did not return 200. The client never retried.

| Event | Failed reads | New leader seen after |
|---|---|---|
| Compose, `docker kill` on the leader | 0 of 1,834 | 9.8 s |
| Compose, `docker stop` on the leader | 0 of 808 | 0.3 s |
| Kubernetes, new image, same portal | 0 of 5,577 | 0.2 s without a leader |
| Kubernetes, `kill -9` on the leader's process | 8 of 2,014, all connection resets | 9.7 s |
| Kubernetes, new image and changed manifest with `SEIKIKA_REPLACES_POLICY` | 84 of 4,357, all 503 `snapshot-not-ready` | Not separated from the rollout |

The 503s in the last row come from instances with the old manifest. They stop answering protected
reads once the new policy is published, and the Service keeps sending to them until their next
readiness probe fails.

**Issue 837.** I started a portal whose Git files directory did not exist. The first read failed. I
created the directory, and the catalog filled 15 s after the failure without a restart.

**Limits.** Each row is one run. The database was a single container, so its failure was not tested.
The nested k3s could not lower a process's OOM score in this session, so I wrapped its `runc` to ask
for 0. That does not touch what the table measures. I did not run the release image, or a cluster
with several nodes. [connector-ha-acceptance.py](../../scripts/connector-ha-acceptance.py) covers
actions and scans in progress, which these runs did not have.
