---
date: 2026-12-17
---

# Typed observation candidate

The [candidate](../../experiments/evidence-contract/candidate/README.md)
tests a narrow immutable record. Keep external admission off. CI and Pages
are separate workflows under one administration, so their agreement cannot
establish operator adoption.

## Reproducible checks

Use the [maintainer lab](../../experiments/evidence-contract/README.md)
from the checkout root. The new code uses existing pinned tools, standard
libraries and the repository's existing GitHub Actions for checkouts, tools
and artifacts. It adds no third-party runtime library or external data service.
Read-only Actions requests are limited to the current repository.

```sh
node --test experiments/evidence-contract/candidate/*.test.mjs
python3 -B experiments/evidence-contract/candidate/handoff_test.py
node experiments/evidence-contract/candidate/conformance.mjs
python3 -B scripts/test_ci_changes.py
```

Separate implementers wrote Python and Go readers and writers from the
[profile](../../experiments/evidence-contract/candidate/profile.md) without
access to the other client's code. All four combinations exchanged six
synthetic records. Each client rejected 88 invalid requests. Added fields
include coverage units, file counts and explicit scan completeness.
The old-reader test uses a restricted schema ceiling in each program.
Independent published versions remain untested.

A local smoke check reprocessed six archived LCOV exports from fa218672.
It reproduced the original coverage summaries and missed ranges. Each
pairing exchanged twelve records including those six. The controlled
archive replayed a 3,330,096-byte trace and denied five operations.
A previously generated web report agreed on six coverage results, five
bronze and one silver. A changed level failed. Those historical captures
came from different checkouts. Only a matching run of the opted-in
[workflow trial](../../experiments/evidence-contract/candidate/README.md#opt-in-on-a-pull-request)
can supply the PR comparison. Check its logs before claiming parity.

## Challenges and limits

Independent reviewers identified three cases missed by an initial check.
Replacing every task digest together defeated an internal consistency check.
An older capture could appear in a partial rerun. Treating a queued Pages
run as eligible could select an invalid comparison. Regression tests now
exercise the independent pin, time bounds and run status. Other negative
cases cover missing subjects, changed line ranges, conflicting schema
versions, malformed archives, wrong destinations, stale results, restricted
access and expiry. The selector test also caught an unclassified CI job.

The proposed [release decision](../design/evidence-contract.md#release-decision)
still needs independently administered deployments, production recovery,
historical replay across releases, delegated trust and privacy review.
The local file removal drill cannot establish erasure across copies.
Pages still collects live evidence. No cross-workflow savings are claimed.
