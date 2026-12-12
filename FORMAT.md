# OpenClauseSpec 0.2.0-draft.2

## One clause

A document is one UTF-8 YAML mapping with exactly the six fields below. Use the YAML 1.2 JSON-compatible data model with unique string keys. For portability avoid anchors, tags, merges and ambiguous scalars. Write booleans as `true` or `false` and integers as unsigned decimal without leading zeros. Quote strings that look like numbers or booleans.

| Required field | Meaning |
| --- | --- |
| `id` | Stable identifier of the obligation |
| `must` | Nonblank statement of what the rule requires and for which unit |
| `why` | Nonblank rationale |
| `fix` | Nonblank guidance for correcting a violation |
| `evidence` | Identifier for the version of the measurement contract |
| `require` | Nonempty mapping of literal nonblank fact names to tests |

Identifiers compare byte-for-byte. Use a lowercase hyphenated UUID URN (`urn:uuid:` followed by 8-4-4-4-12 lowercase hexadecimal digits) or an HTTPS identifier. Use `https://`, a lowercase host of dot-separated ASCII letters, digits and internal hyphens, then one or more nonempty slash-separated segments of ASCII letters, digits, `-._~`. No dot segments, port, query, fragment or trailing slash. Identifiers need no network access. Generate a UUID locally when no domain exists. Keep it when sharing the file.

An edition is the lowercase SHA-256 of all original bytes, including comments and line endings. Preserve the bytes in transit. Update wording or a threshold in place and record the new edition. Give a distinct obligation a new ID. Give an incompatible measurement definition a new evidence identifier, even when the clause ID stays constant. Never resolve conflicting editions by encounter order.

## Decisions

The caller supplies an observation about a chosen subject, with a contract identifier and a flat JSON object of facts. Each value must be a boolean or a nonnegative integer up to 18446744073709551615. No coercion, units conversion or floating point. Reject invalid clauses. Without a usable observation, matching subject and exact evidence identifier the decision is `unknown`.

* A boolean or integer requirement means exact equality of values of the same type.
* `{min: n}` and `{max: n}` each contain one unsigned integer and compare inclusively.
* Each missing fact or mismatch between boolean and integer leaves a gap. Extra well-formed facts have no effect.
* Any known violation gives `fail`, including when a different fact is missing. Otherwise a gap gives `unknown`. Only complete agreement gives `pass`.

The prose must agree with these tests. Reviewers enforce that correspondence. A runner cannot infer it. Scope selection, trust, applicability and exemption are decisions of the consumer. A clause cannot exempt its own subject.

## Example contracts

The example URLs identify the following definitions. They are illustrative names, with no hosted service implied.

**`https://example.org/evidence/test-counts/v1`** measures one completed invocation of the selected unit suite without a case filter. Report integer counts `passed`, `failed` (including errors) and `skipped` (including ignored tests). An empty suite gives three zeros. A compilation or runner failure that prevents measurement supplies no observation. A successful run makes no claim about coverage, unselected suites or their adequacy.

**`https://example.org/evidence/restore-drill/v1`** measures one completed restore into a clean target. `records_match` is true exactly when the restored records match the source snapshot. `seconds` counts elapsed time from start to completed recovery rounded up to whole seconds. Select the intended drill independently. A historic success by itself establishes no current recovery capability.

### Measuring selected test cases

**`https://example.org/evidence/test-counts/v2`** records one completed test invocation under its declared selection. The [suite health clause](examples/suite.yaml) and [selection clause](examples/selection.yaml) use different fields on the same observation. This is a different contract from v1. A consumer must never silently convert between them.

| Field | Count |
| --- | --- |
| `passed` | Selected cases that completed successfully |
| `failed` | Unexpected failures and errors |
| `skipped` | Selected cases marked skipped or ignored, excluding expected failures |
| `expected_failed` | Cases explicitly expected to fail that failed as expected |
| `deselected` | Collected cases excluded by filters before execution |

Each known case is counted in one category only. When a producer cannot distinguish categories it must omit ambiguous counts. A missing count never implies zero. Aborted measurements and unsupported outcomes such as unexpected passes or unresolved retries supply no observation under this example contract. The contracts do not establish how many cases were never discovered, whether skips are justified, or which selection a consumer should accept. Those require separate evidence or policy.

The format reserves no test-specific field names. A different domain can assign its own evidence identifier and define its own booleans and counts.

### Checking a clause with a clause

The OpenClauseSpec maintainers use [clause behavior](examples/behavior.yaml) as a local quality standard for every example in this repository, including itself. It is optional for other publishers. The six-field format is unchanged.

The example contract **`https://example.org/evidence/clause-examples/v1`** measures one well-formed clause against a complete, identified set of examples. Each case supplies facts and a decision expected by the author. Replay the cases, then report four unsigned counts.

| Fact | Meaning |
| --- | --- |
| `passes` | Cases expected to pass that passed |
| `unknowns` | Cases expected to be unknown that were unknown |
| `untested` | Distinct requirements without a matching isolated failure |
| `disagreements` | Cases whose observed decision differed from the expected decision |

An isolated failure is an expected failure in which exactly one requirement is violated and all other requirements pass. Missing or mistyped values for other requirements disqualify the case. A disagreement never counts as an example of the desired behavior. An empty case set leaves every requirement untested. An unavailable case set cannot establish any counts.

The subject is the clause's exact edition. Identify the example set and measuring implementation separately so that changing either invalidates prior evidence. This definition does not prescribe a fixture language. The reference project reuses its existing conformance cases.
