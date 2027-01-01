---
date: 2027-01-01
---

# Independent review of the SQL release candidate

Hold the default switch. Keep the existing job and 0.22 authoritative.
The candidate passed size checks but approved missing or failing evidence.
Even the new DataFusion option loses the standard name in a downstream
query over a checks capture. The [rollout procedure](../design/sql-readiness.md#decide-whether-to-promote)
calls for stopping promotion on a verdict difference.

## What the reviewers checked

Three independent reviewers examined product and release readiness,
SQL correctness, and benchmark validity. The inventory was the staged
tree `5a5d4ef0e502a660eb879705e9d438384752708e` against `a6208f7c`,
before this review changed assessment records. The 84 paths from
`git diff --cached --numstat a6208f7c` included 25 crate files, 17
benchmark files, 11 examples, eight portal files, six experiment files
and 17 other paths. We compared changed lines and coverage by tests
or recorded checks. A default change can affect every existing job,
so we started with decision errors, then examined operator migration,
performance, release gates and what existing assessments could miss.

I repeated the counterexamples on Linux x86-64 with the three executable
digests recorded in [the measurements](../../benchmark/sql-compact.json)
for published 0.22, standard and complete. Standard used the default.
Complete used `--engine datafusion`. I unset `SEIKIKA_SQL_ENGINE` and
used `sql --budget 0 --standard probe`. Each row below gives the process
exit code. Zero means pass, one means the check did not pass and two
means the command stopped with an error.

| Probe | 0.22 | Standard | Complete DataFusion |
| --- | ---: | ---: | ---: |
| Aggregate requiring an ungranted child | 2 | 0 | 2 |
| Same query with 1=0 | 2 | 2 | 2 |
| Empty outer aggregate counting the reference catalog | 1 | 0 | 1 |
| Production owner with numeric zero | 1 | 0 | 1 |
| Same owner rule with quoted zero | 1 | 1 | 1 |
| Integer source with 15 and 3 | 1 | 0 | 1 |
| Same source with 1 and 3 | 0 | 0 | 0 |
| Cast unknown text to integer | 2 | 0 | 2 |
| Cast zero or two | 0 or 1 | 0 or 1 | 0 or 1 |

## An empty outer scan can still require a child

Run without a child grant.

```sql
SELECT 'all' AS subject,
       count(*)=0 AND NOT EXISTS (
         SELECT 1 FROM federation.assessments WHERE level='none'
       ) AS passed
WHERE FALSE
```

SQLite reported a complete pass with zero reads. Its explanation included
`SCAN federation.assessments` but listed no tables or grants. The
[planner](../../crates/seikika-cli/src/sql/sqlite.rs) discards the
dependencies of the entire statement on seeing a literal false predicate.
A global aggregate can still emit a row and evaluate its subquery.
Replacing FALSE with 1=0 restored the missing-child error. A checks file
with the constant subject all and this rule passed, and offline replay
preserved the false pass. Replay equality alone cannot establish correctness.

The same issue occurs with `--portal examples/reference-portal`.
The fixture contains 21 entities. The check below must fail.

```sql
SELECT 'gate' AS subject,
       (SELECT count(*) FROM catalog.entities)=0 AS passed, count(*) AS n
WHERE FALSE
```

Preserve dependencies of reachable expressions. Require a missing-grant
error before evaluating the child query and verify plans as well as rows.

## Type handling changes decisions

Use the reference portal for this check.

```sql
SELECT id AS subject, tier > 0 OR owner IS NOT NULL AS passed
FROM catalog.services WHERE lifecycle = 'production' ORDER BY id
```

Ledger has tier zero and no owner. SQLite passed all three production
repositories. Quoting the zero restored the failure. The
[service view](../../crates/seikika-cli/src/sql/backend.rs) projects the
JSON field without the affinity applied to direct extraction in a query.

For a local `--source t=FILE` use this fixture.

```json
{"command":["printf","[{\"id\":\"a\",\"n\":15,\"ok\":false},{\"id\":\"b\",\"n\":3,\"ok\":true}]"],"columns":{"n":"integer","ok":"boolean","id":"text"}}
```

Run `SELECT id AS subject, n < '5' AS passed FROM byo.t ORDER BY id`.
SQLite loses the declared integer affinity when registering the relation.
Changing 15 to 1 gives a healthy control that passes on every engine.
Test both data sets when migrating a standard.

```sql
WITH counts AS (SELECT 'repo' AS id, 'unknown' AS critical)
SELECT id AS subject,
       CASE WHEN CAST(critical AS INTEGER) = 0 THEN 1 ELSE 0 END AS passed
FROM counts
```

SQLite converted unknown text to zero. Replacing the value with text
0 or 2 gave the expected pass or failure. Define portable comparison
and conversion rules, reject ambiguous conversions and exercise malformed
values before changing an existing job's engine.

## A failed standard disappears from an evidence filter

Run the [production example](../../examples/sql-standards/production.yaml)
with `--portal examples/reference-portal`,
`--source deployments=examples/sql-standards/deployments.json`,
`--budget 0` and a new private `--capture` file. Both engines returned
four passes and two failures, exit 1. Query the capture with
`--from FILE --standard audit` and this statement.

```sql
SELECT 'all' AS subject, count(*)=0 AS passed
FROM evidence.results
WHERE standard='production-readiness' AND result->>'outcome'<>'pass'
```

Both candidate engines returned a complete pass. Filtering on
`result->>'standard'` instead returned a failure on both. The
[capture reader](../../crates/seikika-cli/src/sql.rs) materializes
the optional single-standard flag as the column, which is null for a
checks file. Populate it from the verified checks definition. Require
the outer and inner identifiers to agree for all six decisions. Keep
the separate version 1 replay checks.

## What the measurements establish

The size and local latency data remain useful. The
[release comparison](../../benchmark/sql-packaging.mts) checks a passing
constant standard, successful reads, replay, command metadata and fixture
outputs. Add the negative decisions above before treating this as an
upgrade gate. The older paired Rust benchmark labels arms by position
and can report two SQLite runs as different engines. Its
[assessment](../../.seikika/author-benchmark/assessments/benchmark-claim-fit/proposal/sql-engines.yaml)
explains the replay risk.

The [eight rotating windows](2027-01-01-sql-size.md#repeat-potential-regressions-under-load)
showed standard p95 up 8.6%. Including the first measured 100 batches
in each arm gives 64.76 versus 58.39 ms, up 10.9%. That sensitivity to
the choice of windows makes a blanket no-regression claim unsafe. CI
checks serial slowdowns and load correctness. It has no concurrent
latency gate. The staging Workers served 0.22. Candidate deployment
capacity and the independent operator study remain open.

## What the assessments changed

I revisited eight stale records, filled five gaps on the changed paths
and reopened two current judgments contradicted by the probes. Four
passed, eight failed and three remain uncertain. The four portals had
226 other missing reviews. A fresh assessment can record a failure.

The [SQL review](../../.seikika/sql/assessments/sql-rollout/sql/engine.yaml)
now fails federation. All six native readiness probes and their SQL
counterparts passed on the same checkout. The shadow checks read the
same six facts. They cannot establish that either engine handles the
missing child or a failing capture correctly.

The standard executable shrank from 163,511,304 to 54,331,920 bytes.
Keep the budgets. The rehearsal archive had 85,344 bytes to spare.
Before relying on the release checks, address these gaps.

- The [size checker](../../scripts/check-cli-size.sh) in check mode
  accepted three directories as 4,096-byte executables alongside a valid
  archive. Require regular files, test invalid inputs and exercise the
  optional comparison. The release workflow also checks the real archive.
- A failed backup or initial update in the
  [generator](../../scripts/check-generated.sh) can fall through to a
  successful check. Preserve the write error and test its exit status.
- The [CLI reference test](../../.seikika/assessments/testing-contract-quality/testing-contract/docs-cli-reference.yaml)
  can miss an unfiltered list or a lost live announcement. Check visible
  results and count updates. Run the independent adoption study before
  claiming operators can switch without a usability cost.

The package contracts, release recovery and scorecard ratchet passed
review. The [CI assessment](../../.seikika/adequacy/README.md) still
needs a matching hosted run to establish enforcement of lint, types and
Clippy. The route reader missed 77 of 86 labeled calls in the reference
study. Inspect delegated jobs directly when reviewing a release.
