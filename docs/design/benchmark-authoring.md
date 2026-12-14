# Author a benchmark proposal

*Status:* Implemented in the scoped authoring portal. The published checkout calibration exercises the grader; it establishes no comparative agent outcome.

Maintainers and package authors use this local evidence-track standard before registering a comparison. Seikika carries the judgments, evidence and replay command. Each author supplies their own grader. A proposal can be calibrated without running an agent study.

## Design before collecting outcomes

1. From the consumer checkout, run `seikika describe portal .seikika/author-benchmark`. Find the `benchmark-authoring` scorecard, evidence track, owner and `benchmark-claim-fit` advisory criteria. Identify applicable campaign targets. This focused portal has no active campaign. In Seikika, also consult `maintainer-benchmark` before registering a lifecycle study.
2. State the claim you would allow after a win and the claim you would have to abandon after a loss. Trace the chain from the participant's task through the submitted artifact to the grader's observable. Name the unit, threshold, target population and a concrete limitation. Freeze the rule before seeing comparative results.
3. Create a proposal at `benchmark/proposals.json`. Save the shared conditions and what differs between arms, who holds unseen material, who adjudicates, the starting revision and how to reproduce the observation. Explicitly identify an open calibration as open. Hold model access, time/tool budgets, domain information and stopping conditions constant when comparing agents.
4. Save the proposed design. Find the runnable `seikika skills check` command at the top of the installed skill. From the checkout root, replace its example entity with `proposal:` followed by the actual `id` in your proposal file. Run it and inspect `level`, `findings` and `manualReview`. Exit 1 at designed or registered identifies unfinished checks, including a missing native receipt before calibration. Correct the named finding and rerun the same command; the advisory verdict is separate.

## Require experience before preference

For comparative experience claims in benchmarks, pilots and experiments, the study owner applies the [experience clause](https://github.com/seikika/seikika/blob/main/experiments/benchmark-authoring/experience.yaml). Discovery interviews and design speculation can generate hypotheses. They cannot count as use, preference or effectiveness evidence.

1. Freeze a realistic job, changes in evidence, a strong alternative and matched examples. Include a tempting false approval, an ambiguous case and a genuine success. Keep the oracle outside participant packets. Predeclare which errors matter, ties, invalid attempts, carryover and when the claim must be withheld.
2. Use neutral labels and rotate order and task variants. Hide brands, assignment and sponsor intent without hiding actual tradeoffs. Keep instructions, access and budgets comparable. Have each participant use every alternative they rate. If masking changes the product experience, narrow the claim to the layer actually exercised.
3. Retain the assigned roster, observed invocations, inputs, artifacts, failures and costs where available. Ask for concrete evidence of help or friction, including a location or action for each workflow, a choice or tie, and suspected identities with reasons. Capture guesses after use. Lock the responses before revealing identities. Report recognition, leaks and missing exposure. Never substitute a hypothetical preference for a failed attempt.
4. Have a separate judge compare masked work against independent evidence. Separate observed correctness, perceived utility and measured cost. Report order effects, ties, uncertainty and deviations. A brand leak voids a fully blind claim. Incomplete use precludes a complete paired claim. Preserve the original outcomes when fixing the product. A diagnostic replay does not change the scored result.

For the next crossover, balance both absolute position and which alternative comes later in each pair. With three methods, use all six orders within a block where practical. Check variant difficulty, repeated evidence and how often the first method is chosen. Freeze any order hypothesis before testing it on a fresh group. If learning may dominate, use separate participants for independent first-use outcomes. Never ask them to rank options they did not use.

Record one Boolean per clause requirement across the full planned roster. Use false for a documented violation and omit unknown facts. Audit the receipts and reviewer decisions independently. A passing checklist cannot prove that someone was unaware of the brand.

### Admit a conclusion

On a PR, `mise run check:claims -- origin/main` checks new or edited completed
and archived catalog records. Keep one study per `.seikika/benchmarks/ID.yaml`.
Add `experiments/claims/ID/decision.json` with `report` set to the SHA-256 of
that exact YAML file and `scope` set to `outcome`, `withheld` or `preference`.
The first two permit reporting objective results and explaining a non-result.
Reviewers must reject preference language in either. The check cannot
classify the author’s prose or establish blinding by itself.

For preference, merge three separate records in sequence. Register a new ID
for another round. Keep the identification key, personal data and private
transcripts outside the repo. Obtain approval to share redacted artifacts.

1. Freeze `plan.json` with `designer`, `population` (`people` or `simulation`),
   neutral `arms` and a pseudonymous `schedule`. The controller keeps the
   next trial hidden from participants. Require at least three participants
   and equal exposure per task, position and pairwise order.
2. Seal `responses.json` for that exact roster. Preserve failures. Include
   observed work in order, feedback after the last task, a reference to the
   work, reasons and recognition. If incomplete, withhold the comparison.
3. A separate judge reviews masked outputs against ground truth. Bind the
   decision to both frozen objects using the canonical JSON digest in
   [claims.py](https://github.com/seikika/seikika/blob/main/experiments/benchmark-authoring/claims.py). Record
   independent scoring, grounding, masking and the rationale. Publish
   dissent, uncertainty, order effects and measured costs. The
   [worked fixture](https://github.com/seikika/seikika/blob/main/experiments/benchmark-authoring/test_claims.py)
   includes a balanced simulation and counterexamples. The two historical
   studies use their original sealed replay. Preserve those outcomes.

## Challenge the grader

For an existing proposal, use `seikika skills preflight --entity proposal:ID --portal .seikika/author-benchmark/seikika.yaml` to find its applicable checks and review criteria. For a draft with a failing grader check, the scorecard’s `observedEvidence` includes its registered replay command. You can also read `replayCommand` in the proposal. Run that command on the first runnable draft and after each repair. In the [lookup repair packet](https://github.com/seikika/seikika/tree/main/experiments/benchmark-authoring/calibration-pilot), the same Python command works from either author workflow. The native receipt lists each expected and observed decision, including false approvals and unavailable decisions.

Before expanding the workload, exercise the public entry point with a distinct invalid substitute. For example, if the contract is `python check.py INPUT` with a JSON decision on the final stdout line, actually run `python check.py controls/valid.json` and `python check.py controls/truncated.json`. Save each exit code and unedited stdout. Decode the last line as a consumer would: require the declared acceptance for the valid input and the declared rejection for the truncated input. An earlier diagnostic, missing final line, malformed JSON or wrong verdict leaves the contract unverified. Record what happened before adding more cases.

Choose controls that fail for different reasons. For a speed-and-correctness claim, a slow functional implementation should miss the time target, a fast broken implementation should fail correctness, and a fast functional implementation should pass. For another task, translate those roles into a target miss, a plausible shortcut that violates an invariant, and a positive example. Declare the expected observations before running the native grader. Keep your independent oracle and any hidden cases outside participant workspaces.

Run the grader on all controls and save its original JSON receipt. Bind each control to a distinct scalar observation using a JSON Pointer and explicit acceptance and rejection values. The collector reads the saved file without executing your replay command. Even after the grader changes, a challenged level means the saved observations match; it does not establish that the current grader produced them. Re-run the grader independently from the pinned revision and compare observations before relying on the receipt. Inspect and independently rerun the grader to distinguish a genuine observation from a copied answer key. A permissive grader that accepts a broken artifact must fail the challenged check. Repair the measurement or narrow the claim, retain the negative result, then replay on fresh inputs.

## Review the permissible claim

Request an independent advisory review of `claim-task-alignment`, `grader-validity` and `fairness-and-replay`. Give the reviewer the proposal, native grader, raw receipts and conditions. Cite a counterexample or explain which evidence is unavailable. Automated checks establish structural completeness and the registered control outcomes. A passing check alone cannot establish that the task measures the claim, that the grader is independent, or that another implementation will behave the same way. Prior reviews become stale when a referenced input, grader or receipt changes.

Only after calibration and adjudication, decide whether a scored comparison is warranted. For a Seikika DX benchmark, register the strongest rival, comparator-specific protocol and frozen revisions using the existing [DX benchmark procedure](https://github.com/seikika/seikika/blob/main/docs/design/dx-benchmarks.md). Publish losses, counterexamples and scope limits alongside favorable results.

## Proposal record and native receipts

Place a JSON array of proposals, or an object with a `records` array, in `benchmark/proposals.json`. The reference portal also reads `experiments/*/proposals.json` and `experiments/*/calibration/proposals.json`. IDs must be unique within that portal.

| Fields | Meaning |
|---|---|
| `id`, `claim`, `task`, `artifact` | Stable proposal ID, inference, participant task and observable deliverable. |
| `measurement`, `unit`, `threshold`, `limits` | Procedure name, unit and conditions, decision boundary and a list of excluded inferences. |
| `sharedConditions`, `heldOut` | List of comparable conditions and a statement of material access, blinding and exceptions. |
| `controlRoles` | Map `targetMiss`, `invalidSuccess`, `positive` to three different names from the author's own experiment. |
| `expected` | Map those names and any additional registered controls to Boolean acceptance. |
| `observations` | For each registered control, give a JSON `pointer` in the native receipt and an `equals` scalar representing acceptance. For non-Boolean outputs also declare `rejects`, the distinct native rejection value. Other outcomes are inconclusive. A missing pointer or wrong data type is a failed observation, even on a negative control. |
| `benchmarkSource` (optional) | Path to the measured benchmark entry point. When supplied, the current file must match the native receipt’s `benchmarkSha256` to reach challenged. Other dependencies still need independent replay. |
| `replayFiles`, `graderFile`, `replayCommand`, `receipt` | List of checkout-relative replay inputs, path to grader, independent replay invocation and original JSON evidence location. Paths must stay within the checkout. |

A grader emitting `{"observations":[{"decision":"rejected"}]}` can bind the first observation as `{"pointer":"/observations/0/decision","equals":"accepted","rejects":"rejected"}`. It need not use Seikika field names, control IDs or a supplied fixture implementation. Numeric and Boolean values retain their JSON types. Report errors, infrastructure failures and ungraded attempts separately; an unavailable result is not a measured rejection.

For an isolated consumer, stage the reviewed task assets with `python3 .seikika/author-benchmark/stage.py NEW-DIRECTORY` in the source checkout. Start from the consumer root with Python 3 and the Seikika CLI, workspace connector and runner connector on PATH. Supply your own proposal, grader, inputs and receipts there.


## Sources

- [DX benchmark protocol and pre-registration](https://github.com/seikika/seikika/blob/main/docs/design/dx-benchmarks.md)
- [Authoring workflow and independent behavioral checks](https://github.com/seikika/seikika/blob/main/docs/design/compiled-skill-rollout.md)
- [Checkout calibration and native grader observations](../../experiments/benchmark-authoring/calibration/README.md)
