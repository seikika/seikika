# OpenClauseSpec 0.3.0-draft.1

Public working draft. The words MUST, MUST NOT, SHOULD and MAY are normative. This document defines a single clause, the input to a decision and its outcome. It requires no registry, network, particular programming language or execution of clause content.

## One clause

The input MUST be a single UTF-8 YAML 1.2 document without a byte order mark. Use the [YAML 1.2 Core schema](https://yaml.org/spec/1.2.2/#103-core-schema) with the restrictions below. Validate before evaluation. Any violation MUST produce `invalid-clause`, even if there is no observation. This is a validation error outside the three decisions.

* The root MUST be a mapping with **exactly** the six fields below. Only mappings and scalars occur in this format. Directives, explicit tags, anchors, aliases and merge keys (the key `<<`, even when quoted) are forbidden.
* At every level keys MUST be strings and unique after decoding. Detect duplicates before a parser can overwrite them. All strings MUST consist of Unicode scalar values. Compare decoded strings literally, without normalization, trimming or case folding. Nonblank means at least one character other than space, tab, CR or LF.
* Quoted and block scalars are strings. Plain scalars resolve under Core. Of the non-string forms, only `true`, `false` and unsigned decimal integers are allowed. An integer MUST match the entire ASCII pattern `0|[1-9][0-9]*` and be at most `18446744073709551615` (2⁶⁴−1). Preserve exact precision. Empty plain scalars, nulls, `True`, `01`, `+1`, `-0`, `0x10`, `1.0` and `1e3` are invalid. `yes`, `on` and `2026-01-01` are strings under Core. Quote ambiguous text for older readers. A quoted number is never an integer.

| Required field | Type and meaning |
| --- | --- |
| `id` | Identifier string for the obligation |
| `must` | Nonblank string stating the obligation and its unit |
| `why` | Nonblank string giving the rationale |
| `fix` | Nonblank string describing how to correct a violation |
| `evidence` | Identifier string for the version of the measurement contract |
| `require` | Nonempty mapping of nonblank literal fact names to tests |

A test MUST be a boolean, an unsigned integer or a mapping of exactly one key, either `min` or `max`, to an unsigned integer. No other operators, nesting or extension fields are allowed. A name such as `a.b` refers to one literal key.

Both identifiers MUST match one of these complete forms.

* A UUID URN is `urn:uuid:` followed by 8-4-4-4-12 lowercase hexadecimal digits grouped with single hyphens. No version or variant check is required.
* An HTTPS identifier is `https://` followed by a host and one or more path segments, each preceded by `/`. A host has one or more dot-separated labels matching `[a-z0-9](?:[a-z0-9-]*[a-z0-9])?`. Each segment matches `[A-Za-z0-9._~-]+` and MUST NOT be `.` or `..`. No trailing slash, query, port, fragment, percent escaping or other syntax is allowed. This is a lexical test, without DNS validation.

## Decisions

The caller chooses a subject. It supplies at most one observation for a decision, with the subject binding, evidence identifier and facts. The caller MUST establish that the observation is usable for this exact subject and that its evidence identifier equals the clause's `evidence`. Absent, ambiguous, untrusted or mismatched evidence gives `unknown`. A consumer MUST NOT merge or select conflicting observations by encounter order. Subject representation, trust, scope, applicability and exemptions belong to the caller. A clause cannot exempt its own subject.

Facts MUST be a single UTF-8 JSON object (RFC 8259, no byte order mark). Keys MUST be unique after decoding and nonblank Unicode scalar strings. Values MUST be JSON booleans or integers with the exact spelling and range specified above. Validate the **entire** object, including unused fields. Invalid facts give `unknown` for the whole observation. For example, an extra null invalidates the observation. An extra boolean has no effect.

For a usable observation compare each requirement with the fact of the same name.

1. An absent fact or a boolean where an integer is required, or vice versa, is a gap. Never coerce types or convert units.
2. A scalar test requires exact equality. A `min` test requires the integer fact to be greater than or equal to its bound. A `max` test requires less than or equal. A false comparison is a violation.
3. Any violation gives `fail`, even alongside a gap. Otherwise any gap gives `unknown`. All comparisons satisfied gives `pass`. Order MUST NOT affect this decision.

The prose must agree with the tests. Reviewers enforce that correspondence. A runner cannot infer it.

## Compatibility and versioning

An edition is the lowercase SHA-256 hex digest of all original clause bytes, including comments and line endings. Preserve bytes in transit. Keep an ID when editing wording or thresholds, and record the new edition. Use a new ID for a distinct obligation. Generate a UUID locally when no domain exists. A consumer pinning an edition MUST reject a different digest and MUST NOT resolve conflicting editions by encounter order. Changing fact meaning, type, units or counting conventions requires a new evidence identifier. No implicit upgrades are allowed.

Select a format version out of band. It is separate from the clause edition and the evidence identifier. Each draft is experimental. Implementations SHOULD state the exact draft tested and MUST report an unsupported profile separately from a decision. Introducing syntax, changing validity or changing a decision requires a new profile version and discriminating vectors. Editorial changes can revise the draft label. Consumers SHOULD revalidate pinned clauses and rerun comparisons before opting in.

The repository formatter has reissued the five examples since the standalone draft. All five retain their original decoded values and outcomes. Use the new byte digests when adopting these copies. This draft makes prior portability advice mandatory, fixes Core scalar resolution, and specifies validation and precedence for malformed or mismatched inputs. Recheck older documents for parser-dependent scalars and excluded YAML features. Rewriting or quoting text changes the edition.

## Conformance cases

[conformance.json](conformance.json) is a JSON array. Each case has a unique string `name`, a `clause` string containing the exact YAML text, `facts` containing raw JSON **text** or null for no observation, and `expected` equal to `invalid-clause`, `unknown`, `fail` or `pass`. Encode the two raw texts as UTF-8 without further changes. The optional boolean `subject_matches` defaults to true. The optional string `evidence` defaults to the valid clause's evidence identifier. Assume trust and availability otherwise. These controls simulate caller checks and add no clause fields.

The optional fixture field `expected_basis` identifies the reason for a decision.
For pass and fail the default is `evaluated`. For unknown it is `missing_facts`
and for an invalid clause it is `invalid_clause`. Other unknown outcomes use
`unavailable` for no observation, `invalid_statement` for malformed facts,
`subject_mismatch` or `contract_mismatch`. Neither expectation goes to the reader.

[vectors.json](vectors.json) retains the compact form `[example basename, facts object, expected decision]` for well-formed cases. Use the unchanged bytes of `examples/<basename>.yaml` with matching subject and evidence. These are also the governed example sets for the behavior contract below. The separate validation corpus is outside those sets.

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
