# From a clause to a scorecard

A team wants twelve passing tests and no unexpected failures. A producer
counts test outcomes once. Each adopter can choose a different threshold
and reuse those counts for the same revision and test selection.

```text
 OpenClauseSpec                         Measurement producer
 id, must, why, fix                     subject + snapshot + scope
 evidence, require                      signed counts
          │                                   │
          └─────────► seikika-verify ◄─────────┘
                            ▲
             approved roster and keys
                            │
                  decision per subject
                            ▼
           project.py → runner → Verification
                            │
             scorecard rule → campaign
```

Only the last two lines depend on the portal. The
[clause](../../verification/trial/evidence/policy/twelve.yaml) knows
nothing about kinds, phases or which test runner collected the facts.
The [roster](roster.json) supplies the expected subjects independently of
the producers. The [adapter](project.py) runs the verifier with both
approved digests. It emits one record per clause ID and subject, with the
edition and receipt digest as evidence. The [portal](seikika.yaml)
maps a positive decision to a passing rule.

## Read the decision first

[Compare the archived decisions](https://seikika.com/standards/verification.html#catalog/Verification?view=cards).
Open a subject to inspect the obligation, rationale, selection and available facts.
The disclosure contains the snapshot and receipt digests when present. It also
shows the approved roster digest and a replay command. Substitute the actual
paths for `clause.yaml` and `roster.json`. Check both pins independently before
replaying. The lower disclosure keeps the scorecard and source fields available.

The report recognizes the adapter’s `seikika/assessment/v1` projection.
Each clause, edition and roster gets its own summary. Missing evidence stays
in the denominator and an exemption stays out. Decisions are producer data
in the report. The browser does not authenticate a signature. The example
adapter publishes selected test counts only for its public example contract.
Review each field for disclosure before extending this adapter to private data.

## Run the example

From a development checkout with the portal build prerequisites, Python
with PyYAML, Node 24 and Make, run `mise run test:portable`. This also
installs the standalone JavaScript test dependency from its lockfile.
For a manual run after the build, start at the repository root.

```sh
export PATH="$PWD/target/verification/debug:$PWD/target/debug:$PATH"
export SEIKIKA_CONNECTORS_DIR="$PWD/target/debug"
cd integrations/portal
seikika validate .
seikika report . -o json
```

Run the live command from this directory. The runner resolves its root
against the working directory. Add `--fixtures` to inspect the frozen
projection without invoking the verifier. Fixtures are test data and
cannot prove a live check ran.

| Subject | Evidence | Result | Counts in campaign |
| --- | --- | --- | --- |
| click | 2,682 passed in the selected suite | pass | yes |
| itoa | 11 passed | fail | yes |
| pending | no receipt | unknown | yes |
| guide | approved exemption for this edition | skipped | no |

The result is **1 of 3**. A different suite or signer also produces
unknown. A changed policy or roster with the old approval pin aborts the
job before any records are emitted. An all-exempt roster provides no
positive verification. These are [archived observations](../../verification/trial/README.md)
and two demonstration entries. They make no claim about either upstream
project today.

## Use a local rule in another repository

1. Commit a [six-field definition](../../openclausespec/FORMAT.md).
   Keep its ID when the team shares it. Give incompatible facts a new
   evidence contract. The [CLI guide](../../verification/README.md)
   shows how to distribute one or more definitions in a data-only bundle.
2. Choose a trusted measurement producer for each consumer. Approve the
   source digest, scope, public key and request challenge independently
   of the receipts. Change the roster for a new request. An exemption
   needs a reason, owner, scope and exact clause edition.
3. Configure the runner with paths and both approved SHA-256 values.
   Use a controlled executable search path. Keep approval settings and
   signing credentials outside the control of untrusted changes. A key
   authenticates a producer. The adopter still has to trust its procedure.
4. Archive the exact inputs and verifier report if history matters.
   Publishing the same clause and subject again updates the portal entity.
   The campaign measures obligations. For a service-level score, join
   decisions to service identities and define that aggregation separately.

[The integration test](test.py) also measures the internal clauses against
their examples, signs each observation with a temporary key and projects
the decisions into the same scorecard. This is a local governance exercise.
A deployed portal can replace the runner with a separately operated verifier.
