# Compile and assess portable standards

From the experiment directory, run the following commands with your package and evidence paths.

```sh
python3 engine/compile.py path/to/package --out /tmp/standard-bundle
python3 /tmp/standard-bundle/validate.py --subject subject.json --receipts receipts.json
python3 -m unittest discover -s engine -v
```

A package directory supplies its `standard.yaml`. A file path supplies that file directly. Pass multiple package paths before `--out` to resolve cross-package clause IDs. The compiler needs Python 3.9+ and PyYAML. The complete bundle can move to another machine with Python 3.9+ and run offline without PyYAML. A fresh or empty output directory is installed by atomic rename. An identical existing bundle is reusable. Choose a fresh destination for changed inputs or for directories containing other files. Compilation errors preserve prior output.

## Bundle files

| File | Purpose |
| --- | --- |
| `standard.json` | Compiled packages, local versioned field schemas and their digests, clauses, topological order and origins |
| `sources/<package>/standard.yaml` | Byte-for-byte authored source, portable with the bundle |
| `bundle-integrity.json` | File checksums and the aggregate `digest` accepted by `--expect-bundle-digest` |
| `source-map.json` | Canonical clause ID mapped to source origin, YAML pointer and one-based line |
| `validate.py` and `records.py` | Standalone evidence evaluator |
| `standard.html` and `standard.md` | Human-readable requirements, rationales, applicability, checks, remediation and sources |
| `agent.md` and `SKILL.md` | Agent guidance and skill entry point |
| `.opencodereview/rule.json` and its rule Markdown | Open Code Review routing and clause guidance |

## Verdict data

The evaluator writes one JSON object to stdout. The top-level keys are `subject`, `policyDigest`, `evidenceDigest`, `status`, `counts` (all five final status counts), and `clauses` (sorted by canonical ID). Each clause includes `id`, `origin`, `bindingDigest`, `policyClosureDigest`, `receiptDigest`, `evidenceDigest`, `observed`, `status`, `blockers`, `diagnostics`, and `evidence`. For valid measurements, evidence includes the contract, contract digest, producer name/version, source locator and native values. Invalid or absent measurements have null evidence. Unreadable or invalid input documents produce an `error` object.

| Code | Meaning |
| --- | --- |
| 0 | At least one clause passed and every other clause passed or was skipped |
| 1 | At least one final clause failed |
| 2 | Blocked or unknown assessment, or zero applicable clauses |
| 3 | Invalid input file, malformed subject or receipt envelope, or compiler error |

The evaluator determines scope from independent enrollment before selecting receipts. A missing required label yields unknown. A declared mismatch on kind, phase or any required label yields skipped. It selects a single receipt for the exact contract, subject, revision and phase. The receipt must carry its collector’s expected `contractDigest`. A missing or different digest yields unknown, even when the contract ID and version still match. A stale or foreign receipt cannot satisfy that binding. An ambiguous or malformed potentially matching row yields unknown. Missing evidence is represented by an empty receipt array. Every field in a matching receipt must conform to its declared type and unit contract. A JSON boolean cannot stand in for an integer. The unit is a property of the versioned contract. Collectors must measure in that unit.

All comparisons must succeed. Each applicable clause retains its observed result when a nonpassing prerequisite changes its final status to blocked. The portfolio chooses the first nonempty final status in the order fail, blocked, unknown, pass, skipped. Scope uncertainty takes precedence over running a measurement. A prerequisite outside the subject's scope blocks an applicable dependent clause. Informational relations have no effect on verdicts.

## Identities and hashes

- Canonical identity is `package#clause`. A contract reference is `package#contract@version`. Only explicit compilation inputs resolve dependencies.
- `packageDigest` is SHA-256 over the untouched YAML source file bytes. Whitespace edits change this digest. The source map's `file` is relative to the bundle root, so relocation leaves the pointer and line usable.
- `definitionDigest` is SHA-256 over UTF-8, sorted-key, compact JSON with unescaped Unicode for `{"clause": compiledClause, "contract": compiledContract}`. The compiled clause includes its qualified ID, qualified contract, qualifier defaults and relations. A package version and the complete package source digest are reported separately.
- `bindingDigest` is SHA-256 over UTF-8 sorted-key compact JSON (ASCII-escaped) containing `id`, `definitionDigest`, `subject` (kind, id, revision, phase), and the complete enrolled `labels` object. All hashes have a `sha256:` prefix.

The following digests use the same sorted-key compact JSON encoding as `definitionDigest`.

- `contractDigests` maps qualified/versioned contract IDs to SHA-256 over `{"id": qualifiedContractAtVersion, "schema": authoredContractObject}`. This includes field types, units and descriptions. Each clause origin names its `contractDigest`. A collector pins the specific schema it implements and emits that digest in the receipt. Automatically copying a consumer’s current digest would hide changes in measurement meaning.
- `policyClosureDigest` hashes `{id, definitionDigest, requires}` where `requires` maps each immediate prerequisite ID to its policy closure digest. The source map and verdict expose the same value. A referenced informational clause’s own definition lies outside this closure. `policyDigest` hashes the portfolio’s mapping from every clause ID to its policy closure digest.
- `receiptDigest` hashes the entire valid selected receipt, including its subject, phase, producer, source locator and values. It is null when evidence is missing, out of scope, ambiguous or malformed.
- A clause’s `evidenceDigest` hashes `{id, receiptDigest, requires}` where `requires` maps immediate prerequisite IDs to their evidence digests. This identifies complete measurement inputs, including measurements that fail a check. A missing digest anywhere in the prerequisite chain produces null. At portfolio level, `evidenceDigest` hashes a map from each nonskipped clause ID to its evidence digest when that set is nonempty and complete. These digests cover receipt content. The bytes at referenced artifact locators and the truth of the producer's claims require separate verification.

For offline replay, the validator checks each compiled file and independently recalculates the contract, clause and prerequisite digests. Supply the `digest` value from an independently trusted release record using `--expect-bundle-digest`. The value hashes the canonical file index. The ZIP or seal JSON file has its own separate byte checksum. The engine relies on the publisher and operator to authenticate authors and producers. A collector supplies the correct execution boundary, records exact native commands and retains source artifacts. The validator never executes receipt content or dereferences locators. Human and agent projections use trusted author prose. The Open Code Review route covers the staged bundle's clauses, with subject enrollment selecting the applicable subset during review. Its emitted structure and linked file were checked locally.
