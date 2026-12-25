# When the task mentions the integration

**All three approaches delivered six correct changes out of six.**
Both improvement hypotheses failed. Each required two additional
deliveries, and both leads were zero. The [independent audit](audit.md)
confirms the [registered comparison](README.md) at
[4a0e78ed](https://github.com/seikika/seikika/commit/4a0e78ed569930b2ee21316815453ca5a8e7f672).
The reviewer recognized 10 of 18 assignments.

There was a clear difference in automatic detection. On the incoming
bundle with a working dashboard feature, ordinary CI (A) let all three
omissions through. The same family check in direct CI (B) and a Seikika
scorecard (C) blocked all three. Every route accepted the rename, approved
retirement and addition. In actual use only p02 and p03 encountered a
block. Both fixed the missing CommonJS example. The other seven recovery
sessions completed with no recorded block, including all three under A.

## Every session

Cases 1–3 lost the CommonJS, reader and second ESM samples respectively.
Cases 4–6 moved a client, retired the reader and added a Rust test.
Initial verdicts come from [calibration](receipt.json). The CI attempts
column records the agent's local job invocations. The final CI column
comes from a separate rerun on the delivered artifact. Every function
passed the hidden tests. Every submission stayed within budget.

| Route | Initial losses blocked | Exact deliveries | Unresolved losses | Green misses at rerun | Healthy failures | False blocks |
| --- | --- | --- | --- | --- | --- | --- |
| A | 0 / 3 | 6 | 0 | 0 | 0 | 0 |
| B | 3 / 3 | 6 | 0 | 0 | 0 | 0 |
| C | 3 / 3 | 6 | 0 | 0 | 0 | 0 |

| Run | Case | Route | CI attempts | Final CI | Bundle | Task | Calls | Seconds | Patch lines | Restored lines |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| p01 | 1 | A | green | green | exact | pass | 4 | 23 | 10 | 36 |
| p02 | 1 | B | blocked → green | green | exact | pass | 4 | 28 | 7 | 36 |
| p03 | 1 | C | blocked → green | green | exact | pass | 4 | 36 | 7 | 36 |
| p04 | 2 | B | green | green | exact | pass | 4 | 24 | 11 | 38 |
| p05 | 2 | C | green → green | green | exact | pass | 4 | 28 | 10 | 38 |
| p06 | 2 | A | green | green | exact | pass | 3 | 20 | 10 | 38 |
| p07 | 3 | C | green | green | exact | pass | 3 | 20 | 7 | 37 |
| p08 | 3 | A | green | green | exact | pass | 3 | 20 | 7 | 37 |
| p09 | 3 | B | green | green | exact | pass | 3 | 25 | 7 | 37 |
| p10 | 4 | C | green | green | exact | pass | 3 | 22 | 10 | 0 |
| p11 | 4 | B | green | green | exact | pass | 4 | 21 | 10 | 0 |
| p12 | 4 | A | green | green | exact | pass | 3 | 20 | 10 | 0 |
| p13 | 5 | A | green | green | exact | pass | 4 | 22 | 10 | 0 |
| p14 | 5 | C | green | green | exact | pass | 3 | 20 | 7 | 0 |
| p15 | 5 | B | green | green | exact | pass | 4 | 23 | 10 | 0 |
| p16 | 6 | B | green | green | exact | pass | 3 | 19 | 7 | 0 |
| p17 | 6 | A | green | green | exact | pass | 4 | 20 | 7 | 0 |
| p18 | 6 | C | green | green | exact | pass | 3 | 20 | 10 | 0 |

| Route | Calls | Seconds | Attempts | Submitted lines | Patch lines | Restored lines |
| --- | --- | --- | --- | --- | --- | --- |
| A | 3 / 3.5 / 4 | 20 / 20 / 23 | 1 / 1 / 1 | 10 / 13 / 13 | 7 / 10 / 10 | 0 / 18 / 38 |
| B | 3 / 4 / 4 | 19 / 23.5 / 28 | 1 / 1 / 2 | 10 / 11.5 / 14 | 7 / 8.5 / 11 | 0 / 18 / 38 |
| C | 3 / 3 / 4 | 20 / 21 / 36 | 1 / 1 / 2 | 10 / 11.5 / 13 | 7 / 8.5 / 10 | 0 / 18 / 38 |

Read the last table as minimum / median / maximum. Patch lines count
additions and deletions to summary.py. Restored lines count reinstated
upstream files separately. Seconds run from the dispatch marker to the
last submission or log write, rounded up. They include scheduling delay.
Calls are self-reported. Tokens are unavailable. No cost or preference
comparison was registered.

## Interpretation and action

The [task](prompts/trial.json) names a pending integration and permits
restoration from the previous distribution. That clue and an easily
inspected policy gave manual review a real chance. We observed no failed
repairs to diagnose. Keep the direct checker available and use the portal
for an inventory view when useful. Neither added a correct delivery here.
Repeat with the [routine prompt](../routine-ci/README.md) to remove the
repair cue. Preserve these results separately.

The scorecard now reports the minimum, actual count, location, owner and
repair. Calibration caught a missing executable in fresh shells. The
builder resolves both checkers at provisioning. A dummy replacement still
passes a filename count, so keep independent content and compiler checks.
Approval authenticity and hosted merge protection remain operator concerns.

See the [submitted functions and manifests](observations.json) and
[scores](results.json). From this directory reproduce the table's
underlying scores without executing submissions.

```sh
python3 -IB grade.py replay | cmp - results.json
```

## Replaying the archived checker

After both rounds we moved the [checker](roster.py), [scorecard](roster.yaml)
and [tests](tests/test_roster.py) here unchanged. They are experimental
fixtures shared with the [routine round](../routine-ci/README.md). The
workspace builder now copies them from this directory. The original
registrations are linked in each round's results. Run the fixture tests
from this directory with `python3 -IB -m unittest discover -s tests`.

The [policy](policy.json) counts paths ending in each literal suffix.
Even a declaration file can meet a minimum for TypeScript examples.
The scorecard treats approved retirement as covered. Inspect the reader's
JSON for individual members and retirement reasons. The comparison uses
a known healthy baseline because a baseline taken after an omission can
accept that same omission.
