# Does the later presentation predict preference?

This diagnostic follows the [professional comparison](../README.md) and [benchmark authoring standard](../../../docs/design/benchmark-authoring.md). In the first trial all twelve agents chose whichever of the playbook and declarative rule they saw later. This observation is exploratory. A separate reversal tests its predictive value. Preserve the original grades.

## Prediction and action

Before collecting new responses, predict at least 10 of 12 fresh agents will select the later of the playbook and declarative rule, across at least three domains. Count a tie or another choice as a miss. Four or fewer correct predictions contradict the pattern. Otherwise the diagnostic is inconclusive. If supported, avoid drawing any comparative preference conclusion from these two small order-sensitive panels and use a separate between-subjects trial in future. If contradicted, investigate the original order effect as sample-specific. Neither outcome selects a product.

## Design

Use the original preflight, authors, evidence, generator, raw policies, wrapper, grading, feedback, blinding, official procedure and invalidation rules unchanged. The only assignment change is to reverse each original three-packet sequence, retaining the original method–variant pair. Numeric IDs move from 11–22 to 31–42. A separate empty store and fresh agents prevent feedback contamination. This completes all six permutations in each domain across both rounds. Repeated tasks and the same model limit inference. No between-session user identity linkage or claim of causation. The coordinator holds the first-round judgments. The judge gets shuffled work without feedback or labels and applies the diagnostic rule after masked scoring.

Use reversal/prepare.py to regenerate allocation and prompts from the parent protocol. Run the parent's calibrate.py and replay.py with the new schedule in an isolated copy, then replay.py against the new sealed sessions. Grade the order prediction separately. Publish all responses and quality distributions including unsafe passes. An absent, duplicated, ungrounded or leaked response voids the paired inference. Test positive, target-miss and broken inputs before collecting outcomes. Review controls independently.

## Reproduce the completed comparison

This section was added after scoring. From this directory with Python 3 and the trusted verifier on PATH, run the controls and replay both sealed rounds. Expect four successful controls, eight hits in the reversal and a passing experience check for each round. The original pre-registration is at `17a062c979e170cb4ad61c38b917a5b9771d7e3e`.

```sh
python3 -B order.py
python3 -B ../verify_use.py
```
