# OpenClauseSpec authoring contract v1alpha1

A package declares what an enrolled subject must satisfy, how to measure it, and what someone can do about a failure. An operator chooses which subjects enter a review, their owners, and which failures block work. The source is UTF-8 YAML. One package supplies one `standard.yaml`. The validator consumes strict JSON. New packages use `openclausespec/v1alpha1`. The compiler also reads the legacy pilot identifier `standards.seikika.com/v1alpha1` with identical clause and evidence semantics.

## Write an obligation

The following is a complete small package. An author can use YAML block scalars to write paragraphs. Each clause has a durable name, title, obligation, rationale, remedy, selector and check. Version the package when publishing different source bytes.

```yaml
apiVersion: openclausespec/v1alpha1
package: release-practice
version: 0.1.0
title: Release evidence
contracts:
  publication:
    version: 1
    description: Count the built release artifacts covered by a verified checksum.
    fields:
      missing: {type: integer, unit: artifacts, description: Artifacts with no verified checksum.}
clauses:
  - id: publish-checksums
    title: Supply a checksum for every release artifact
    must: Every built artifact in the release inventory has a verified checksum.
    rationale: A consumer needs to identify the bytes that passed verification.
    fix: Generate the missing checksum and repeat verification against the release inventory.
    applies: {kind: Release, phases: [publish], labels: {}}
    check:
      contract: publication@1
      all:
        - {field: missing, op: eq, value: 0}
    requires: []
    seeAlso: []
    links: []
```

Package and local IDs use lowercase ASCII kebab case. Stable clause identity is `package#clause`. A title, package edition, source digest, local scorecard rule name and destination subject each have a separate identity. Use a new ID if replacing a requirement with another obligation. The pilot accepts one edition of each package in a compilation. Supply all referenced packages as explicit inputs. Fields outside the implemented grammar, duplicate YAML keys, duplicate IDs and unresolved relations are errors. [Example package](examples/checksums/standard.yaml) · [Compiler](engine/compile.py)

## Define what a KPI means

A contract declares its collection boundary and owns a positive integer version. Each field has a type, unit and description. Describe which subjects, time or revision, tools, targets, units and exclusions the producer actually covers. All declared fields are required in the matching receipt, even when an individual clause reads only a subset. `integer`, finite `number`, `boolean` and `string` are distinct. All predicates must hold. Equality uses the declared type. Ordering (`gt`, `gte`, `lt`, `lte`) requires a numeric field. Aggregation and attribution belong in a versioned collector with its own controls.

The contract ID for the example is `release-practice#publication@1`. Its **contractDigest** is SHA-256 over compact sorted-key UTF-8 JSON for `{"id": qualifiedContractAtVersion, "schema": authoredContract}`, using unescaped Unicode, no extra whitespace, and the prefix `sha256:` on the hex digest. The compiler exposes the exact expected value in `standard.json.contractDigests` and each clause origin. The producer pins the schema it implements and sends that pin in every receipt. Changing a field unit, description, scope or measurement method under a reused identity can change what past evidence means. The publisher checks cumulative release history and the consumer independently checks the wire pin. The producer needs a new contract version for changed meaning and a fresh matching measurement.

## Enroll first, then measure

A subject has `kind`, `id`, `revision`, `phase` and a string-to-string `labels` map. The operator enrolls subjects from an inventory independent of the receipt stream. The required selector matches kind, one of the named phases and each declared exact label. An explicitly contrary enrollment is skipped. A missing required label produces unknown. A package may run on its native kind or through an operator profile which maps another local kind and identity onto that subject. Retain both identities in the report and review the adapter's actual evidence coverage. [Example subject](examples/subject.json)

A receipt identifies exactly one contract and digest, subject kind/ID/revision, phase, producer name/version, artifact locator and values. One matching receipt is required. Missing, unversioned, stale, partially identified, ambiguous or ill-typed measurements cannot establish conformance. For concrete JSON with a real digest and raw measurements, use the [example subject](examples/subject.json) and [example receipts](examples/receipts.json). A local path or producer name establishes a provenance claim. Verify the retained bytes and the producer's authority before using that claim in a gate.

## Give each relation a meaning

| Construct | Meaning in this edition |
| --- | --- |
| `requires` | Directed, acyclic prerequisite on the same canonical subject. All prerequisites must pass. The result retains the raw observation, changes the final result to blocked, and names the blocking prerequisites. Compiling a cross-kind prerequisite rejects the unsupported join. |
| `seeAlso` | A navigable relationship between clauses. It can cross packages and kinds, and may cycle without changing a verdict. |
| `links` | External source citations. A citation provides context. |
| Operator binding | Assigns the subject selector and identity mapping, accountable owner and local advisory or required policy. |

A passing clause must be in scope, have complete conforming evidence, and have passing prerequisites. A measured violation yields fail. A valid receipt with an observed violation can still be blocked by a prerequisite; the report preserves both facts. Portfolio status gives precedence to final fail, blocked, unknown, pass, skipped, in that order. A portfolio with no applicable clause exits incomplete.

## Ship and verify an edition

The compiler preserves the exact source bytes, canonical clause, package edition, SHA-256 source digest, one-based line and JSON Pointer. A **definition digest** covers the compiled clause and evidence declaration. A **policy closure digest** also covers its transitive normative prerequisites. A **binding digest** includes the specific enrolled subject and labels. A **receipt digest** covers the full selected measurement. A **clause evidence digest** covers its own receipt and the prerequisite evidence closure. A portfolio evidence digest is present when every in-scope measurement in that portfolio is complete. Use these separate values to explain whether a change came from the standard, enrollment or observation. [Hash definitions and command reference](engine/README.md)

The bundle contains executable Python for an offline consumer, source YAML, source map, human HTML and Markdown, an agent skill, and Open Code Review rules. The artifact seal inventories their bytes. Record the seal’s `digest` value through an independently trusted distribution channel and verify the archive before executing shipped code. The validator’s `--expect-bundle-digest` accepts that value. A matching checksum can detect mixed editions and file changes. Issuer and collector authenticity require an external trust policy. A runtime can translate these verdicts into local review policy and link each outcome back to the clause.
