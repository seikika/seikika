---
date: 2026-12-29
---

# OpenFGA 1.23.1 with Seikika

Seikika moves from OpenFGA 1.22.1 to 1.23.1. Everything below passed on Linux x86-64 with Postgres 16.

## Why

[CVE-2026-137181](https://github.com/openfga/openfga/security/advisories/GHSA-637h-v79h-mvqf) affects
OpenFGA from 1.10.3 until 1.23.0. When a check runs out of time, its answer can be wrong if the model
uses `and`, `or` or `but not`. Seikika answers most checks from its snapshot and asks OpenFGA for the
rest: reads of a shared database outside a snapshot, memberships that contain each other, and every
check when `verify` is on.

We tried to provoke a wrong answer with a database that answers too late. In 1,200 checks for each
version, both 1.22.1 and 1.23.1 refused with an error. The upstream change closes a race, so this does
not show that 1.22.1 is safe.

1.23.1 also stops OpenFGA from closing healthy Postgres connections when a request is cancelled.

## What was compared

| Question | Result |
|---|---|
| Database schema | The migrations in the sources of 1.22.1, 1.23.0 and 1.23.1 are the same |
| Archives | All five that `seikika install` can fetch match the release's `checksums.txt` |
| License | Unchanged, Apache 2.0 |
| Breaking changes in 1.23.0 | Library interfaces, `Grpc-Metadata-*` headers and malformed query parameters: Seikika uses none |

## What ran

| Check | Result |
|---|---|
| Tests of `seikika-authz`, `seikika-serve` and `seikika-model`, among them local answers against OpenFGA for random models | Passed |
| M2, M3 and M4 acceptance, `security-smoke.py`, install tests | Passed |
| `experiments/operations/rehearse.py upgrade`: released 0.20.0 with 1.22.1, this build with 1.23.1, and back | Same catalog at each step |
| The same script: OpenFGA killed, Postgres stopped or frozen, two instances | Met |
| Server image built with `experiments/deployment/image.sh` | Contains 1.23.1 |

The published 0.20.0 image could not be downloaded here, so upgrading that image and going back is left to
the image rehearsal on GitHub.
