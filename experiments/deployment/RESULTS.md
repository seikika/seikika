# Deployment rehearsals: results

*About the box. The checks and their bars are in [README.md](README.md).*

**Conclusion.** Kubernetes meets 12 of 13 checks, and a Linux host meets 12 of 12. The miss is a change of the
portal's policy: readers get HTTP 503 for two to three seconds while an approved change goes live. The first rehearsal
could not have got this far with a portal that reads Kubernetes, GitLab or Backstage, because the published
image did not contain those connectors.

## Machine

4 CPUs, 15 GB, Linux x86-64, on 26 December 2026. Three k3s v1.34.1 nodes, Postgres 16 and six clients share it. The
programs are built from the Backstage effort branch with the image fixes and the changes that came with this
folder. The images have Ubuntu 24.04 under them. These are single runs of the last round.

## Kubernetes

| Check | Saw | Verdict |
|---|---|---|
| `install` | Ready and serving through the ingress in 4.4 s, with no warning from Pod Security | PASS |
| `restricted` | Two pods on two nodes, a read-only root, no cluster token | PASS |
| `access` | 200, 401, 401, and no connection from another pod | PASS |
| `secrets` | No credential in seven places | PASS |
| `upgrade` | 0 of 1,888 reads failed | PASS |
| `rollback` | 0 of 1,789 reads failed | PASS |
| `changed_portal` | Without approval 0 of 4,098 reads failed, and the log names the setting. **With approval 292 of 1,549 failed, over 2.4 s** | MISS |
| `pod_lost` | 41 of 1,800 reads failed, over 0.6 s. The connectors moved in 7.5 s | PASS |
| `node_drained` | 0 of 1,653 reads failed | PASS |
| `node_lost` | 62 of 1,284 reads failed, over 46 s | PASS |
| `database_lost` | 503 while Postgres was away. Reads were back 0.6 s after it, and no pod restarted | PASS |
| `own_account` | The portal showed its own workloads | PASS |
| `removal` | Nothing left behind. The Secret and the data stayed, and the same values served again | PASS |

[Raw results](results.json)

The round before gave the same verdicts for the checks it reached, with 366 of 1,562 reads failed in `changed_portal` and
86 of 1,562 in `pod_lost`. It could not finish `removal`: a practice node had deleted the image. `cluster.sh`
now keeps images.

## Linux host

| Check | Saw |
|---|---|
| Installation | Ready within a second of its start. HTTPS answers a person and refuses a stranger |
| `/metrics` on the public name | 404 |
| Credentials | Another user of the host cannot read them |
| systemd's exposure rating | 4.8 of 10, where lower is better |
| A crash | It starts again, and no process of the old one is left |
| The database starts late, or the host restarts | It serves once the database is there |
| Upgrade | 1.0 to 1.8 s without an answer |
| Stop | 0.7 s, and no process is left |

## Faults found on the way

| Fault | Now |
|---|---|
| The image lacked 11 of the 22 programs that a release builds | It has all of them, and a test compares the lists |
| `seikika install` failed in a Dockerfile that builds on the image | It works |
| A portal without a database stopped with "Permission denied" | It starts, and the message names the directory |
| A relative path in the manifest found an empty catalog in the image | The image works in the portal's directory |
| Kubernetes asks for the health twice a second and more, and each answer was a log line | Successful probes are logged at debug level only |
| There was no chart and no guide from installation to removal | `charts/seikika`, a guide for Kubernetes and an example for a Linux host |

## Limits

- An approved policy change interrupts reads. The old instances stop answering once the new policy is active, before the
  load balancer knows the new instance.
- A lost node interrupts reads until Kubernetes notices, here after 46 s. A cloud's load balancer may be faster or slower.
- No managed cluster, managed database, public certificate or arm64 machine was tried.
- The chart was installed from this checkout. Publishing was tried against a local registry, not GHCR.
