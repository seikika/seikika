---
date: 2026-12-16
---

# Evidence contract compatibility and recovery


Can we separate a measurement from its deliveries without publishing a permanent
format? The [pilot](../design/evidence-admission.md) stayed private. We exercised
a [draft contract](../design/evidence-contract.md) with a second implementation
of the encoder and a temporary SQLite ledger.

## Reproduce

Run the [example](../../examples/evidence-replay/README.md) in a clean checkout
on Linux. Include the optional contract check inside the same subshell.
The [experiment](../../experiments/evidence-contract/README.md) also runs without
a measured checkout using synthetic data.

## Results

At `fcb03685` the example logged six Rust executions, five captures and ten reuse
events. The report and assessment queue each reused the same 237 records with
matching attempt IDs and hashes. The baseline passed with the documented skips.
Other collectors still ran. These counts measure work avoided inside one job.

All 18 draft checks passed locally with that capture on Node 24. Python encoded
six packets. The reader rejected partial delivery, accepted reverse order and
treated the original order as a retry. All six percentages and observation times
matched the receipt. The comparison covers those fields only.

Early review found that empty inventories never expired and the adapter reset
row ages to receipt time. It also found that mixed tasks could share a projection,
a stale delta could revive a removed ID, and a partial restore could silently omit
data. The regression tests now exercise these failures. Direct process exit
before commit left no publication. Exit after commit and before acknowledgement
left one publication, and the retry added none.

The paginated source, federation grants and remote shard deliveries are simulated.
The test harness signs with ephemeral keys. It supplies no evidence of real
provider consistency, independent key management, complete data erasure or safe
hosted deployment. Those remain [release questions](../design/evidence-contract.md#release-decision).
