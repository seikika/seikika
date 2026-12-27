---
date: 2026-12-26
---

# Deployment rehearsals on Kubernetes and a Linux host

Every deployment path that the guides describe was installed, changed under traffic, broken and removed on one
machine without any account. The results and their limits are in
[`experiments/deployment/RESULTS.md`](../../experiments/deployment/RESULTS.md).

## What Backstage users expect

Read in the Backstage documentation and the source of its Helm chart (`backstage/charts`). Its deployment pages
cover Docker, Kubernetes and scaling. Its chart has an ingress, autoscaling, a disruption budget, a network policy,
an HTTPRoute, a ServiceMonitor and an optional Postgres. `charts/seikika` has all of these but the Postgres
(D01MAT8Z8RVY6F89SCWBMM8ZHZX).

## Running k3s inside a cloud session

| Obstacle | What works |
|---|---|
| Pods do not start, because a nested container cannot lower its OOM score | A wrapper around runc that asks for 0. Mount its directory, not the file: runc copies itself through that directory |
| `get.helm.sh` and GHCR's blobs are blocked | Helm from the `alpine/helm` image, kubectl from `dl.k8s.io` |
| Programs built here need a newer C library than Debian 12 has | A test image on Ubuntu 24.04 |
| Images disappear from nodes when the disk is over 85% full | `--kubelet-arg=image-gc-high-threshold=100` |
| A forced pod deletion is not a crash, because the process still gets its signal | `kill -9` on the node |
