# What could we freeze first?

Keep immutable observations as the smallest candidate. Leave the wire format,
transport, storage, trust policy and retention choices open. The maintainer
lab tests how the box could carry a tool's output from a repository to a
portal. These files define no public API. See the [release criteria](../../../docs/design/evidence-contract.md#release-decision).

## Reproduce a disagreement

With Node 24 at the checkout root, run the shared comparison and its negative
controls. Use the [full rehearsal](../README.md) for the two sites and pilot inputs.

```sh
node experiments/evidence-contract/alternatives/compare.mjs
node --test experiments/evidence-contract/alternatives.test.mjs
```

For the complete rehearsal, use this command to see the individual
questions. Check that `trial:signature-security` passes and
`trial:signature-semantics` stays open.

```sh
work=$(mktemp -d)
mise run rehearse:evidence "$work/report"
target/debug/seikika report "$work/report/portal" --fixtures --all
```

Find the attestation result in the Node output. The signed 100% claim reverses the decision at
80% for an export containing 76 hits in 100 lines. The correct key verifies
the claim. Without a separately available original the reader cannot check
the calculation. Compare the hybrid result. Its second calculation detects
the mismatch. With the separate blob removed the projection remains readable
and verification returns unknown. The native reader can make the same mistake
if its own parser is wrong.

| Isolated stream | Can reparse | Can read without a parser | What the fault exposes |
| --- | --- | --- | --- |
| [Native](native.mjs) | Yes | No | A faulty reader changes the interpretation of pinned bytes |
| [Normalized](normalized.mjs) | No | Yes | Changed producer facts can keep the original digest |
| [Attestation](attestation.mjs) | No | Yes | A trusted key can sign those changed facts |
| [Hybrid](hybrid.mjs) | While the blob is available | Yes | A detached original makes verification possible and brings retention obligations |

The [standards review](standards.md) describes the borrowed conventions.
The [driver](compare.mjs) uses one agent-written implementation per stream,
a shared set of native parsers and the same expected answers. The readers
receive no private key. The driver simulates a trusted packet digest just
before delivery. It checks each decoded answer independently against the
fixture. Only the attestation carries a signature. None proves the signer
ran the intended tool. The packet and each optional blob have separate
1 MiB limits in this trial. The size comparison sums each successful first
delivery once, including any blob. It excludes retries and fault probes.

## Candidate meaning

One [journal](observation.mjs) serves one authorized scope. Its input is a
complete observation of one fact set. A progress event can describe an
incomplete job. The event grants no authority over the surrounding inventory.

| Value | Meaning in this experiment |
| --- | --- |
| `meta.source`, `meta.id` | Issuer namespace and event identifier. Within a stream, the same pair with unchanged contents represents a retry. Changed contents conflict. A fresh event can have the same digest. |
| `meta.subject` | The thing observed, such as a particular revision. It is independent of the receiving portal. |
| `meta.time` | Observation time in UTC with milliseconds. Delivery time cannot refresh it. Individual source windows and row times remain typed facts. |
| `meta.type` | Versioned interpretation of the facts. The evaluator must understand it before making a decision. |
| `meta.mediaType`, `meta.digest` | Format and SHA-256 of the exact input bytes. Retention and access are separate decisions. |
| `facts` | A nonempty object of portable JSON values. Units, identity of upstream inputs, procedure, completeness and task definition belong to the applicable fact type. The journal checks structure only. |

These names and encodings are local test choices. An upstream grant is still
needed to bind the namespace to a producer, tenant and permitted operation.
The journal does no secret filtering. Minimize data and remove credentials
before projecting facts or retaining originals. A verdict or instruction
embedded in facts has no authority to schedule work, advance a cursor or
change an inventory. Unknown types must remain unevaluated.
An empty page cannot authorize clearing an inventory.

The [correction drill](evolution.mjs) retains an original interpretation
and a corrected one linked to the same parent. A reader limited to the
first schema withholds the second decision. Removing the parent from the
available inputs makes both judgments unknown. The controller retained the
source for this drill. It tests direct dependencies only.

## How to challenge this result

The [corpus](corpus.mjs) includes three line-count examples, exported workflow
attempts, an npm registry and lockfile pair, and synthetic records for model
output, human review, telemetry, compliance, derivation, progress, incremental
pages, privacy and expiry. These cases test representation. They cannot
establish that model probabilities are calibrated, consent was granted or
an upstream window was complete. The privacy marker remains in both forms
that carry originals. A fact digest may itself identify sensitive contents.

Add a case with its own expected facts and projection. Update the independent
test roster and the measured-run check in [qualifications](qualifications.mjs).
Preserve a changed verdict as a failing test before changing a reader. For a
new format supply a separate encoder and decoder, exercise malformed input
and record both missing information and newly retained information. Compare
release pairs and independent operators before proposing a public commitment.
