---
date: 2026-12-25
---

# Uncached reads without OpenFGA calls

The first reads after a catalog change are now faster than Backstage's on the
[comparison harness](../../experiments/backstage-compare/README.md), where 0.17.0 lost them. This
records the causes, the measurements behind
[D01MAP3HSZ6WC7N5ZJVVH3G7HJ1](../decisions/D01MAP3HSZ6WC7N5ZJVVH3G7HJ1.md) and what stays slow.

## Causes

- A filtered list at 10,000 entities asked OpenFGA about 400 questions on the first read of each
  snapshot. They dominated uncached reads.
- Every read queried the Postgres publication head twice. Reads that arrive together now share one
  query, asked after the read has run.
- Since v0.8.0 a read of one entity walked every entity to find its outgoing relations. The snapshot
  now keeps an index of them.

The last two also slowed cached reads. They were still on `main` at `87f8df9` and are the regression
from the November build that the round 4 rehearsal reported.

## Measurements

The harness's `measure.py` ran three times per arm, with the arms alternating on one 4-vCPU VM. Each
load lasted 5 seconds. Cells are medians at 10,000 entities. Every run passed the harness's
equivalence gate and every response was 200.

| Measure | `main` 87f8df9 | This change | Backstage 1.58.0 |
|---|---|---|---|
| Uncached get, requests/s | 1,663 | 25,865 | 2,813 |
| Uncached get, p95 ms | 15.5 | 0.66 | 9.27 |
| Uncached filtered list, requests/s | 17.2 | 1,054 | 575 |
| Uncached filtered list, p95 ms | 1,084 | 19.6 | 67.9 |
| Cached get, requests/s | 13,442 | 39,541 | 2,381 |
| Cached filtered list, requests/s | 2,677 | 3,169 | 241 |
| Catalog readable, s | 2.51 | 2.35 | 42.2 |
| Recovered after restart, s | 0.84 | 0.83 | 3.34 |
| Memory under load, MB | 178 | 189 | 817 |

One run with `SEIKIKA_AUTHZ_CHECKS=openfga` gave 2,070 uncached gets/s and 16.0 uncached lists/s, so
the list gain comes from answering checks in process.

These are development builds and three runs on one machine. They are not a scored round. The
measured binary predates the merge of the effort branch, which changed no read path.

## Authorization evidence

- About 47,000 decided checks over random models and tuples matched OpenFGA 1.22.1. Another 6,800
  were left to OpenFGA. Some tuples went straight into the Postgres table to cover ones its write API
  refuses.
  Each rule type it answers (direct, userset, wildcard, `or`, computed and `from`) was both allowed and
  denied at least 180 times in each run. The test fails if one drops to 100.
- Two instances on one Postgres served 4,000 to 5,500 reads while a membership was added and removed
  40 times. No read that began after a removal was published showed the entity.
- With the check after the read deleted, that test failed, so it does detect a leak.

`scripts/m3-acceptance.sh` runs the tests that need Postgres.

## What stays slow

- A model whose visibility uses `and` or `but not` still asks OpenFGA. Its first filtered lists stay
  near 16 requests/s.
- Cached gets remain below the 56,500 requests/s recorded for the November build on another machine.
  The remaining Postgres query is what stops one instance from serving an entity that another has
  revoked.
- Graph and explain views still walk the catalog for incoming relations.
- An instance that finds a snapshot already published reads the installed tuples back to compare them.
