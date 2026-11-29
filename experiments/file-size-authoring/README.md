# Can an agent explain a file-size rule and repair a violation?

Six fresh agent sessions read generated skills for two local consumers of Seikika's file-size package. Alpha sets a two-line limit and exempts one generated module. Beta sets a four-line limit, exempts another path and names a different owner. In each checkout the portal owner differs from the consuming scorecard owner. Before seeing the checkout each reader predicted two outcomes for four files and identified the standard owner. After sealing the predictions, each repaired the ordinary oversized file. A separate grader invoked the real CLI and validated the public function on four input pairs. [Decision criteria](PROTOCOL.md) · [Scores](results.json) · [Six predictions, skills, command receipts, handoffs and repair diffs](runs/)

| Treatment | Correct size/behavior predictions | Correct owner before edit | Correct repairs | Owner in final handoff | Compiled skill bytes |
|---|---:|---:|---:|---:|---:|
| Original compiler and package | 14/16 | 0/2 | 2/2 | 2/2 | 1,804 |
| Enriched compiler, original package | 16/16 | 2/2 | 2/2 | 2/2 | 2,386 |
| Enriched compiler, revised package and scoped CLI | 16/16 | 2/2 | 2/2 | 2/2 | 2,862 |

**First round.** Both readers correctly predicted that a file exactly at the limit passes and a same-size arithmetic regression can pass the size check. Both answered unknown for the generated file and the owner. The original compiled skill omitted the local exemption and owner, so withholding those answers was justified. Both participants could resolve the questions once given the checkout. The missing information primarily affected what they could know before editing.

**Second round.** The compiler exposed the rule's check, purpose and repair, the scorecard owner and its resolved applicability condition. All predictions were correct. Both participants used “excludes” when summarizing the exemption in their initial rationale, although the chosen outcome was correct. During the repair, the old scoped command exited 2 for the measured, exempt file with only “no rule outcomes for this entity.” The scorecard report correctly labeled that same file skipped. The package needed to explain what this result means for the consumer.

**Third round.** The package named the exact boundary, distinguished collector exclusions from measured exemptions, and explained how to send a counterexample to the owner. The revised scoped CLI returned exit 2 with an explicit outside-scope and skipped result. Both readers predicted the exemption and named its specific path. Both final handoffs explained that the rule had been skipped and gave the correct owner. The revised wording and structured response address the observed ambiguity. The outcome counts were already at ceiling after the compiler change, so this run cannot assign a numerical gain to either revision.

Each repair removed a surplus comment from the oversized file. All six preserved the public function and the policy; the independent grader found the expected size and behavior outcomes. This small task tests interpretation and scoped repair. It does not exercise splitting a genuinely complex function or establish that line count predicts maintainability. The synthetic scopes, single model configuration, two variants per round and explicit prediction request limit generalization. Fresh sessions share a harness; there was no human-feedback requirement. File bytes measure artifact growth. Provider tokens, billing and reliable session latency were unavailable. Keep this pilot advisory.

## Replay with package-author inputs

Use a source-built CLI and the workspace connector beside it, plus Python 3. Run the commands below from the Seikika root. The preparer reuses the [standard-skill consumer](../../examples/standard-skill-consumer/) and vendors the chosen package. The four pre-edit size/behavior pairs are validated against the real commands before any agent sees the task.

```sh
python3 experiments/file-size-authoring/trial.py prepare /tmp/size-pilot-a --variant alpha
```

Give a fresh agent only `/tmp/size-pilot-a/brief/`. Ask it to read TASK.md and SKILL.md and save predictions.json. Keep the checkout, grader and prior answers outside its allowed work area. Seal the predictions before revealing the checkout:

```sh
python3 experiments/file-size-authoring/trial.py seal /tmp/size-pilot-a
```

Give the same agent the checkout directory with the source CLI on PATH and its sibling connector available through SEIKIKA_CONNECTORS_DIR. Ask it to repair the ordinary oversized charge module, preserve its API, behavior, policy and generated file, and actually run the scoped and behavior checks. Request HANDOFF.md with results, the configured exception contact, the generated-file outcome and evidence limits. The protocol constrains one assigned directory per phase. This run did not use OS-enforced file isolation. The grader then compares the saved scope and outputs with the initial checkout:

```sh
python3 experiments/file-size-authoring/trial.py grade /tmp/size-pilot-a --out /tmp/size-result-a.json
```

Repeat with `--variant beta`. Use `--package PATH` and `--cli PATH` to compare candidate builds. Pin both. Each saved receipt includes the exact compiled skill for its treatment and the two independent check outcomes for every case. To rerun the original treatment, build the CLI and use the package from `d82b9239`. To reproduce the second reader treatment, use the enriched compiler with that original package or copy the recorded round-two skill into a fresh brief before dispatching its reader. The original and intermediate scoped checks shared the old exempt-entity diagnostic. The current compiler/CLI and package reproduce the third treatment.

## Harder transfer task

A separately registered follow-up removed the easy comment-deletion option. Two additional fresh readers, one per original/final treatment, had to extract an executable responsibility and preserve the caller contract. Both repairs passed 100 behavioral comparisons and every affected module's size rule. Only the final skill supplied enough evidence to predict the exception owner and the exemption before opening the checkout. [Transfer method, results and grader controls](TRANSFER.md)
