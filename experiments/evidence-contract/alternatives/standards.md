# Which parts of an observation already have a standard?

Keep the **meaning of an observation** independent of the bytes carrying it.
The box can reuse event formats, signed statements and content descriptors
while leaving tools' native formats intact. The maintainer lab explores the
path from one repository to a central portal. It grants no public authority.
Keep [evaluations and verdicts](../../../docs/design/results-spec.md) downstream.

## What the four candidates exercise

Each row describes a restricted local implementation. The
[comparison tests](../alternatives.test.mjs) check behavior on shared inputs.
A local round trip cannot establish conformance with a third-party client.
For example, the lab restricts JSON encodings in ways a general reader would
have to reconsider. Reuse here means testing a convention in the lab.

| Candidate | Convention reused | Failure that matters before adoption |
| --- | --- | --- |
| [Native](native.mjs) | [CloudEvents 1.0.2](https://github.com/cloudevents/spec/blob/v1.0.2/cloudevents/spec.md) with [JSON binary data](https://github.com/cloudevents/spec/blob/v1.0.2/cloudevents/formats/json-format.md) in `data_base64` | A new reader can reinterpret the same bytes. Pin the projection procedure and reproduce old results after an upgrade. |
| [Normalized](normalized.mjs) | CloudEvents JSON `data` with typed facts and a source digest | A missing field may become essential to a later rule. Recompute from an independently retained original or report the new fact as unknown. |
| [Attestation](attestation.mjs) | [in-toto Statement v1](https://github.com/in-toto/attestation/blob/v1.0.1/spec/v1/statement.md) over the export digest, a lab predicate and an [envelope](https://github.com/in-toto/attestation/blob/v1.0.1/spec/v1/envelope.md) using [DSSE](https://github.com/secure-systems-lab/dsse/blob/v1.0.0/protocol.md) | A trusted signer can sign an incorrect projection. Verify payload type and exact bytes with an enrolled key, then check scope and independently validate the producer. DSSE's optional key ID is an unauthenticated hint. |
| [Hybrid](hybrid.mjs) | [OCI 1.1 descriptors](https://github.com/opencontainers/image-spec/blob/v1.1.1/descriptor.md) bind media type, digest and byte size for an inline projection and a separate native blob | The blob can expire while facts remain readable. Check both against a trusted root, test denied reads and apply retention to derivatives. Registry distribution remains untested. |

CloudEvents consumers may deduplicate on `source` and `id`. Treat the two
CloudEvents trials as isolated streams. Publishing distinct events for one
execution on a shared stream needs distinct event identities and an explicit
link to that execution. Conversely, two executions may yield identical export
digests. An in-toto subject identifies the artifact by digest. Counting unique
subjects would lose one execution.

## What to keep at the edges

These are design assessments of the linked primary sources. They carry no
compatibility claim. The [existing adapters](../native.py) cover narrow
JUnit and SARIF inputs. Other dialects require their own evidence.

| Format | Proposed boundary | Revisit when |
| --- | --- | --- |
| [CDEvents testing](https://github.com/cdevents/spec/blob/v0.4.1/testing-events.md) and [in-toto Test Result](https://github.com/in-toto/attestation/blob/v1.0.1/spec/predicates/test-result.md) | Reuse lifecycle events and suite results where already emitted. Derive expected tests independently. | A cancelled shard and a skipped case survive conversion, including their effect on completeness. |
| [SLSA provenance](https://slsa.dev/spec/v1.1/provenance) | Reference builder identity and build definition for an artifact. Reject a universal build requirement for human reviews and provider observations. | A verifier can bind the measured artifact to an authorized builder and the intended inputs. |
| [SARIF 2.1.0](https://github.com/oasis-tcs/sarif-spec/blob/main/sarif-2.1/schema/sarif-schema-2.1.0.json) | Keep runs, invocations and findings native. Zero findings alone cannot establish scan coverage. | A second scanner preserves suppressions, locations and partial failures. |
| [JUnit legacy XML](https://github.com/junit-team/junit-framework/blob/r5.11.4/junit-platform-reporting/src/main/java/org/junit/platform/reporting/legacy/xml/LegacyXmlReportGeneratingListener.java) | Treat this as a family of producer dialects. Restrict the reader to tested suite shapes. | Independent runners agree on retries, nested suites and case identity. |
| [LCOV tracefiles](https://github.com/linux-test-project/lcov/blob/v2.2/man/geninfo.1) | Preserve file and line counts. Reject a percentage as proof of a complete source roster. | Merging shards reconciles duplicate paths, exclusions and missing files against that roster. |
| [OpenTelemetry metrics](https://github.com/open-telemetry/opentelemetry-specification/blob/v1.40.0/specification/metrics/data-model.md) | Preserve intervals and aggregation temporality in a telemetry adapter. Defer a shared scalar model. | Reset, late and overlapping windows replay without double counting. |
| [OpenLineage](https://github.com/OpenLineage/OpenLineage/blob/1.31.0/spec/OpenLineage.json) and [PROV-O](https://www.w3.org/TR/prov-o/) | Map run inputs, outputs, derivation and attribution at export. Defer a mandatory lineage graph. | Cross-portal derivations can identify every affected decision after source revocation without leaking restricted edges. |
| [CycloneDX 1.6](https://github.com/CycloneDX/specification/blob/master/schema/bom-1.6.schema.json) and [SPDX 2.3.1](https://spdx.github.io/spdx-spec/v2.3.1/package-information/) | Keep bills of materials as inputs. Qualify component references by document and version. | Two documents reuse local IDs and disagree on dependency scope without silently merging components. |

## Challenge the smallest contract

Consider a hypothetical parser correction. A new procedure changes the
reported coverage from 70% to 80% on the same bytes. Overwriting the first observation
loses the explanation for yesterday's verdict. Assigning a fresh execution
would inflate the sample count. Represent the correction as a linked derivation
with its own procedure version. Demonstrate replay of both judgments and count
one execution before promising correction semantics.

A reader also needs an authenticated scope, a source-specific meaning for time,
a definition of each fact and unit, and a policy for unavailable originals.
An append-only record alone answers none of those questions. Hold the
[release decision](../../../docs/design/evidence-contract.md#release-decision)
open for each unsupported use.
