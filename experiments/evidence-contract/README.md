# Exercise the evidence contract draft

Can an independent encoder deliver the same observations in a different order,
while a reader rejects unauthorized or incomplete updates? This maintainer
experiment tests the [proposed rules](../../docs/design/evidence-contract.md)
in a disposable SQLite database. It has no path into a report or a hosted store.

## Reproduce

Use Node 24, Python 3.11 or newer and mise from the repository root.

```bash
mise run test:evidence-contract
```

To include actual Rust observations, use the private directory from the
[self-portal example](../../examples/evidence-replay/README.md) during the same job.
Set `work` to the directory it printed.

```bash
SEIKIKA_TRIAL_INPUTS="$work/inputs" \
  SEIKIKA_TRIAL_SHA256="$(sha256sum "$work/inputs/plan.json" | cut -d' ' -f1)" \
  mise run test:evidence-contract
```

CI passes the original plan digest through a separate step output.
The second run adds one test. It checks the pinned Rust receipt, invokes the
[Python encoder](./producer.py) for each expected crate and signs the packets
with an ephemeral Ed25519 key. The [Node reader](./interop.test.mjs) rejects
a missing shard, accepts reversed order, retries in the original order and
compares each subject, percentage and timestamp. It never starts a Rust test.

## How to read the vectors

- [The interoperability test](./interop.test.mjs) fixes one exact draft 0.0
  example. Its trusted request contains an ordered address, subject, task digest,
  delivery, generation, mode, parts and approved drops. Each part names a
  producer, source measurement and expected IDs. Arrays are ordered.
- [The decoder](./wire.mjs) binds the selected minor and request with SHA-256
  over the UTF-8 prefix `seikika-trial\n` followed by compact JSON with recursively
  sorted keys. Request labels use a restricted ASCII alphabet. The signature
  covers the exact compact UTF-8 packet. The trial accepts only JSON that survives
  a Node parse and stringify byte for byte. This rejects duplicate keys.
- A packet supplies version, required features (currently none), request digest,
  zero-based shard index, completion, capture time, rows and optional metadata
  inside `extensions`. Time is Unix seconds. A row carries ID, time and an integer
  percentage, or null for a tombstone. Draft 0.1 exercises negotiation only.
- [The ledger](./admission.mjs) stores the signed bytes alongside the controller
  request and derives current values from the latest checkpoint and subsequent
  changes. Retry identity ignores arrival order. Repartitioning an entire
  measurement preserves its identity. The sample count measures distinct
  producer IDs paired with measurement IDs in one scope.
- [Failure scenarios](./admission.test.mjs) include process exit on either side
  of a commit, damaged restore, revocation, replay, approval of an empty inventory,
  paginated provider responses and restricted child publication.

## Limits

The controller, clock, database and grants are trusted. Keys live for one test.
The model limits each publication to 32 packets of at most 1 MiB and 1,000 IDs
each. It requires a checkpoint after 32 state changes. Logical pruning drops
old payloads and observations but retains deduplication metadata. It cannot
prove physical erasure, detect a wholesale rewind of trusted storage or bound
the lifetime of that metadata. History access is for a trusted auditor only.
The [research log](../../docs/research-log/2026-12-16-evidence-contract-compatibility-and-recovery.md)
records what passed and what remains untested.
