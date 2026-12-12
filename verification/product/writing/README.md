# What can a developer safely conclude?

The maintainer group's technical product owner chooses the claims and approves the English examples. CLI maintainers own the [capture and measurement tool](measure.py). The verification CLI carries and checks its evidence. Keep the reviewed wording next to the measured interaction. A new claim needs review even if a script can already match the words.

1. Name the operation, object and observed outcome. A successful command can report missing evidence or a failed rule.
2. Show what is still unknown alongside confirmed findings. Define the population and denominators.
3. Before asking for confirmation, explain what changes, what might be lost and how to check the result.
4. If an operation was refused, tell the developer which input to change and what will be accepted.

## How we check the four examples

| Clause | Scope of the observation | Counterexample |
| --- | --- | --- |
| [Discovery](discovery.yaml) | Root package.json under the current coverage policy, without a report. Check the notice before the table, how to create and supply a report, and an unmeasured row with zero evaluations and zero observed failures. | Appending “Safe to merge. All checks passed.” invalidates the reviewed message. |
| [Partial](partial.yaml) | Same subject, real renderer, synthetic report for this Git revision with a failed rule and an unknown rule. Require zero fully evaluated out of one, one subject with failures and both named outcomes exactly once with separate roles for follow-up. | Deleting the failure or counting the evaluation as complete misleads the reader. |
| [Preview](preview.yaml) | [write-readme](../../../examples/federated-actions/repo/.seikika/seikika.yaml) in a temporary checkout. Verify the exact operation, entity, portal and authored disclosure before confirmation. | Moving the warning below the command or replacing the target makes the message unsafe. |
| [Refusal](refusal.yaml) | The same action with input `short`. Compare the diagnostic and minimum length to the JSON schema. | A ten-character minimum contradicts the twenty-character requirement. |

The versioned evidence IDs in these clauses refer to these exact English fixtures. Each Boolean represents the corresponding comparison in the table. For coverage, v2 of `approved_context` also checks the selected path, HEAD, policy digest, and, when supplied, the snapshot and report digest. A v1 observation cannot establish these new requirements. A commit ID alone cannot identify working tree edits. Role guidance does not establish that a support queue exists or that a team accepted a handoff. Definition pointers refer to locations within source documents. File-based assignments have no such pointer. The mixed case counts one error for each expected rule that is absent, duplicated or wrong. The preview accepts both reviewed warning phrasings in the adapter. Safe new variants can still fail. Review the full copy before adding one. Use a new contract for a changed scope or meaning.

## Reproduce

From the checkout root, build the [verification CLI](../../README.md), Seikika CLI and workspace connector. Use an absolute path in `VERIFY` to select an alternative verification build. The example below assumes the default Cargo target directories.

```sh
export PATH="$PWD/target/debug:$PATH"
export SEIKIKA_CONNECTORS_DIR="$PWD/target/debug"
verify=${VERIFY:-target/verification/debug/seikika-verify}
writing=verification/product/writing
dir=$(mktemp -d)
python3 -B "$writing/measure.py" capture "$dir"
python3 -B "$writing/measure.py" test "$dir"
for case in discovery partial preview refusal; do
  "$verify" run "$writing/$case.yaml" "$dir" -- python3 -B "$writing/measure.py" "$case"
done
```

Capture pairs Markdown and JSON invocations, checks exit codes and stable Git revision, independently hashed coverage policy and CLI bytes, redacts the confirmation token, and confirms that the temporary README is unchanged. No confirmation is sent. Keep the captured directory immutable. The CLI hashes that directory as the subject. A digest identifies a sample and cannot authenticate its producer. Run on a trusted checkout with a fresh build and no concurrent edits. Never submit the synthetic mixed input as a real score report.

[Counterexamples](controls.py) exercise the rendered text and change the supporting context. A mismatched revision, report digest or target leaves the observation unknown. Unexpected command exits or malformed captures stop measurement. [Behavior examples](vectors.json) cover each comparison independently. No result authorizes a release or confirms a user's understanding. Before changing the disclosure, ask a developer to predict the file affected, how to recover and what a successful check proves. Record their reasoning and any disagreement outside the deterministic rule.
