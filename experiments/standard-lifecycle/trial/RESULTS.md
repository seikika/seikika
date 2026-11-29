# Six teams tried to ship two versions of a writing standard

**Neither arm met the lifecycle endpoint.** Seikika scored 0/3 successful teams. The native Markdown, scripts and CI arm also scored 0/3. The registered bar required at least two Seikika successes and a lead of at least two teams. All six maintainers handed off design notes. Only one native team delivered either release to independent consumers. This trial gives very little information about the relative cost or quality of maintaining a standard after adoption.

| Team milestones | Native | Seikika available |
| --- | ---: | ---: |
| Registered teams | 3 | 3 |
| First design note received | 3 | 3 |
| First working-kit checkpoint received | 1 | 0 |
| First release handed off | 1 | 0 |
| Second release handed off | 1 | 0 |
| Releases passing clean adoption and compatibility in both versions | 0 | 0 |
| Teams meeting the full primary endpoint | 0 | 0 |

The exercise used the F06 option-documentation disagreement. Teams had to ship an initial rule, receive feedback, and revise their standard when descriptions mentioning obsolete flags became insufficient evidence. Twelve new consumer pages included an exact declaration, mentions in other options' descriptions, longer option names, complete and partial help, and changed evidence. An independent author froze the labels before the model calls. All 24 release-specific labels and the updated-page policy counterfactuals also matched the separate open calibration implementation. [Protocol](../README.md) · [Frozen allocation commitment](commitment.txt) · [Machine-readable results](results.json)

## Where the first releases stopped

Four maintainers reached the 24,000 generated-token limit before handing off their kit. Two were in each arm. One additional Seikika maintainer's provider call timed out after its design note was accepted. The failed slots remain in the denominator. A missing release prevents downstream review and migration, so there are no observed adoption or v2 times for those slots.

The workflow required explicit JSON handoffs and an actual kit-file path for the checkpoint. Some participants created nested return directories, wrote files using shell without completing the checkpoint, or tried to run programs at different paths from where they wrote them. Draft files existed for all five missing releases. The checkpoint evidence and model receipts cannot tell us how many would have finished under an ordinary interactive coding harness. First-release author time ranged from 192 to 541 seconds (median 479) in the native arm and from 222 to 442 (median 358) in the Seikika arm. These times include failed handoffs and the provider timeout. A shorter failed session cannot establish an efficiency benefit. The reported model usage covers responses for which the provider supplied telemetry. [Original handoffs, work-in-progress drafts, shell receipts and independent reviews](evidence.zip)

## The written rule and the shipped checker disagreed

After the five failed first-release slots ended, the reviewer inspected every unsealed draft separately, without the allocation. On three independent examples, four of five drafts allowed a reviewer to derive all the intended decisions from the prose. Only three drafts included an executable checker. All three missed at least one example. One Python checker accepted a longer option by substring even though the author's guide explicitly said it should fail. Another checker printed a failure on all three inputs. These diagnostic decisions were excluded from the primary score. [Exploratory third-party draft review](draft-review.json)

The native team that reached consumers showed a different failure. Its quick start claimed no external dependencies, but its checker imported PyYAML and failed on clean Python. Once the reviewer supplied that dependency, the second-release checker accepted `--outcome-file` as evidence for `--outcome` and rejected a valid bare declaration. Its README promised distinct process statuses for CI. The reviewer observed exit zero on failures. The v2 impact note discussed the change, but its promised v1 bundle and receipt file were missing. These failures would matter to an adopter even with a more forgiving handoff format.

## What the readers did during migration

The two first-release readers returned the same twelve top-level decisions after folding case. Nine matched the oracle. One used the required lowercase values and earned 9/12; the other used uppercase throughout and earned 0/12 under the registered interface. Each reader wrote a helper to interpret the pages. The uppercase reader explicitly worked around the YAML dependency. The strict score measures machine compatibility as well as editorial judgment.

Both second-release readers exhausted the generation budget without a final handoff. One left a twelve-page working draft. Its script set `refresh_source = True` for every page and copied its change-in-verdict flag into its policy-only answer. Exactly **one** help packet had changed; the other eleven could be reused under the new standard. This unscored artifact illustrates a migration problem: applying a new rule to old evidence and collecting new evidence are different operations. We observed no completed migration from which to estimate a between-arm effect.

## What this measures about Seikika

Three maintainers had the released Seikika 0.2.1 CLI, the matching workspace/runner connectors and generic version-matched reference material. One inspected the CLI using `which seikika` and `seikika --help`. Its unsubmitted draft called Seikika's own help as the subject of a flag check. The recorded sessions contain no completed Seikika-managed conformance or migration run. Release 0.2.1 predates the newer skills preflight workflow from PR #207. This comparison tested optional access to that released toolchain during standard authoring. It provides no estimate of the benefit of successfully using the newer workflow.

The immediate opportunity is specific: give a standard author a clean-consumer check that exercises the published instructions against independently chosen examples. A reviewer should be able to see the intended decision, the checker's actual verdict, and the exit status an adopter's CI would receive. A comparison of lifecycle productivity needs participants in both arms to get past the first handoff. A public, unrelated end-to-end authoring rehearsal through the **actual model harness** would reveal whether participants can reliably submit a valid release within the budget before more private cases are spent.

## Conditions and replay

Three matched pairs used separate conversations with Workers AI's GLM-4.7-Flash at temperature zero. Each author had up to 25 minutes per release, and each reader had 15 minutes per phase. Each role phase allowed up to 18 model responses and 24,000 generated tokens. A participant could execute local commands in an offline container. The host passed only the assigned release and phase inputs. The two readers on a team worked independently, retaining their own conversation across releases. The same allocation, stop rules, model and budgets applied in both arms. The independent release assessor did not receive the allocation or case key; artifacts could reveal their toolchain. Shared provider scheduling and repeated input context affect time and token totals.

To verify the published endpoints and costs without calling a model:

```sh
python3 experiments/standard-lifecycle/trial/replay.py --check
```

[Replay and fresh-run instructions](REPRODUCE.md)
