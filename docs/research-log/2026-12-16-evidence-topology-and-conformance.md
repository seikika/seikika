---
date: 2026-12-16
---

# Evidence topology and conformance

The [draft](../design/evidence-contract.md) raised two questions. Does the
reader preserve a measurement across delivery patterns? Can another implementer
interoperate using a written description? The [lab](../../experiments/evidence-contract/README.md)
exercises both without enabling external admission.

## Reproduce

Use the lab instructions for Node 24 on Linux and run `mise run rehearse:evidence`
with a new output directory. Use the optional private capture for the full check.
Open the generated `index.html` locally. Each scenario records the order of
execution, delivery, rejection and retry. The JSON includes the seed, model
trace digest and the [scorecard](../../experiments/evidence-contract/portal/seikika.yaml).

## Observations

Four agents independently implemented the same [profile](../../experiments/evidence-contract/profile.md)
in Rust, Go, Python and TypeScript. They had no reference implementation as input.
All four interpreted opaque extension values as ASCII labels. The shell producer
was written with the reference available. The 20 pairs exchanged 13 batches
each over three minor versions. All four readers passed 53 rejection cases
each, including duplicate packet fields and a correctly signed oversized body.
The first run exposed a numeric property ordering difference in JavaScript.
Independent review found duplicate packet fields could survive parsing in
one reader and three readers handled malformed top-level fields differently.
Each discrepancy now has a regression case.

A bounded search exercised 540 transitions across 36 reachable states. It
found a deleted row could return when folding an old observation after an empty
checkpoint in memory. Replaying from the stored checkpoint already rejected
the stale row. Both paths now agree. Seed 708 exercised 100,000 sequences of
12 transitions. The first 32 sequences also ran through the signed SQLite ledger.
The model has two row IDs, two tasks, two timestamps and two values. It cannot
prove arbitrary histories safe. Generation breaks equal-time ties. Real destructive
consumers need source ordering semantics and a reviewed tombstone policy.

The deployment drill raced two local receiver processes against one database.
One generation committed. The loser was rejected. Retries after two lost
responses, a quiescent restore and a version-limited restart succeeded.
The 16-portal trial models organizational boundaries on one machine.
Revocation at each federation hop was explicit. Automatic transitive revocation,
independent operations and provider consistency remain open.

## Data sources

The [Actions export](../../experiments/evidence-contract/fixtures/actions.json)
retains six completed pull request runs from
[c52e0733](https://github.com/seikika/seikika/actions/runs/49918778831).
The [npm export](../../experiments/evidence-contract/fixtures/npm.json)
contains only names, versions and integrity values obtained from the public
registry for the [frozen browser test lockfile](../../experiments/evidence-contract/fixtures/playwright-lock.json).
The offline tests also consume local SARIF, generated JUnit and lockfile data.
These samples say nothing about unobserved upstream pages or future versions.

The internal shadow trial compared five sources, 237 scalar projections and
their original timestamps or receipt times. The same measurements produced
the same failing IDs at thresholds 50, 80 and 100. These comparisons exercise
transport and selected data fields. They do not establish full rule parity,
independence of observations or production savings.
