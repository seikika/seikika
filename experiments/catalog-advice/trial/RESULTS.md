# What fresh operators actually did

Three fresh assessors wrote one advisory each. Six other operators independently reviewed the three cases in matched pairs. A fresh adjudicator saw the evidence and six shuffled answers under new IDs. The adjudicator applied the [frozen rubric](REGISTRATION.md) before the conditions were revealed. All participants used the same inherited model settings with no override. These were agent simulations in a constrained packet, with one operator per condition per case and no observation of real operator adoption or time saved.

| Case | Without advice | With advice | Observed difference |
| --- | --- | --- | --- |
| A · Semantic rubric installed | All four judgments passed ([sage](decisions/9510.md)) | All four passed ([copper](decisions/7e19.md)) | Both operators tested a genuine false pass and kept the existing rubric. Added advice produced no judged improvement. |
| B · Semantic rubric removed | Mixed first action, other judgments passed ([willow](decisions/04c8.md)) | Mixed scope and first action, other judgments passed ([ochre](decisions/e402.md)) | Both questioned the old pass. The baseline proposed a rule-level review if absent. The advice recipient repaired a single rule and overstated the package inventory as portal-wide. |
| C · Live collector availability unknown | All four passed ([amber](decisions/43ed.md)) | Mixed executable trial, other judgments passed ([violet](decisions/2a55.md)) | Both held the level claim pending live evidence. The baseline explicitly checked that the rule accepted the output and mapped permissions. The advice recipient stopped at saving outputs. |

The second-stage advice added no independently judged advantage on these three pairs. The transfer case and removed-rubric case each produced a weaker decision on one dimension with advice. One observation per condition cannot establish causation. Participants had already received short, task-specific evidence that included both the relevant saved rationale and the effective inventory. A larger catalog, or different packet preparation, may change how much the narrative contributes. Ease of collecting that evidence is a separate question the comparison did not measure.

The three [original advisories](advisories/) show interpretive value and failure modes. The missing-rubric assessor explicitly spotted the contradiction that the matching subject hash did not capture. Its receiver still dropped the inventory boundary and did not restore the missing semantic review. In C, the receiver repeated the advice's “save outputs” shortcut. A future trial should name the precise scope with each absence claim, make the proposed change address the capability gap, and require acceptance of live evidence by the intended rule. Compare any revision to the same packet-only alternative with new operators and held-out cases. This pilot supplies no evidence for a gate, adoption metric, or default deployment.

## Inspect or replay

[One example decision brief](decisions/04c8.md) shows a baseline operator connecting the two sources and choosing a trial. [All six verbatim briefs](decisions/), the [blind judgment](BLIND-JUDGMENT.md), the [case and condition key](allocation.json), and the [second-blinding key](judge-key.json) are retained. The prompt-to-operator bytes are prompts/operator.md + newline + the case JSON, plus newline + `Operator advisory` + newline + verbatim markdown in the advice arm. Each assignment records the exact SHA-256. The same bootstrap instructed each operator to read its single opaque envelope; no operator received scorer notes, comparison labels or another operator's work.

From the catalog-advice experiment directory, verify the original bytes by substituting the archived initial prompt path in the receipt:

```sh
for receipt in trial/scaffold.sha256 trial/round.sha256; do
  sed 's|  assessor.md$|  trial/prompts/assessor-round1.md|' "$receipt" | sha256sum -c -
done
```

The scaffold was frozen locally before the authors generated advice. The full rounds were frozen locally before recruiting downstream operators. For packet generation, create two checkouts of 7d94674ca036dca502eb55485e90aa558b46e504. In the second remove only the `rule-quality` rubric item under `rubrics` in packages/meta-scoring/fragments/catalog.yaml, preserving the historical assessments. Invoke `python3 trial/round2/verify_inputs.py INTACT_CHECKOUT REMOVED_CHECKOUT SEIKIKA_BINARY` from the experiment directory. This read-only verifier projects the original candidate fields from the updated collector and checks the frozen case bytes. The original packets.py entry point writes its output; it is preserved as historical evidence. We used the seikika binary from ada6aa35. The generator checks that A and B differ only in the declared rubric list. The original `meta-rule` subject hash and both saved reviews are identical across them.
