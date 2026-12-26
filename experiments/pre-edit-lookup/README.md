# Can the author predict the checks before editing?

In three merged changes, the pre-edit lookup found all four measured page, package and schema scorecard assignments. The compiled-skills page did not exist in the first parent of PR #198. The lookup still identified its site scorecard before the page was created. For the PR #204 schema and page edits, the lookup found different obligations for the two paths. The predicted rule names, owners and tracks matched the post-edit report. These comparisons used the selected historical focused portals; whole-repository CI also runs other jobs. [Frozen protocol](PROTOCOL.md) · [Before and after receipts](results.json)

| Comparison | What the later check showed |
|---|---|
| New operator guide, PR #198 | The predicted site scorecard evaluated the new page after the merge. |
| Existing report-ui manifest, PR #202 | The package scorecard, its rules, owner and track matched. |
| Schema and guide in PR #204 | Both scorecards matched. The merge **introduced** a writing rubric that was absent on the parent. The parent lookup missed that new obligation; a refreshed lookup recovered all four criteria and the declared evidence inputs. |
| PR #204 downstream exemption rehearsal | The merged consumer rehearsal added an exemption for a generated file. The previous policy forecast an active size rule and campaign. After the fixture applied the exemption, the scorecard skipped the file and campaign membership disappeared. Rerunning the lookup agreed with both. This replays a published **test consumer**, not a production policy change. |
| Two standards matching a prospective source path | In the same local portal both active size rules and both campaigns matched after saving the file. Growing the saved file to four lines failed only the three-line budget. Executing the literal CI commands reported by the lookup produced exit 1 for the baseline check and 0 for the reporting step. |
| Missing content, excluded files and policy drift | A line-count-dependent selector deferred before the first save and resolved afterward. A registered future writing page could become published or draft; the same pending forecast permitted both outcomes. A collector-excluded file received no rule. Editing the exemption policy after obtaining a forecast required a fresh lookup. |

Each after-edit oracle comes from a separate `report -o web` invocation. For an applicable rubric we also obtain a real `assess brief`. The stable-policy comparisons distinguish missing active assignments, wrongly active assignments and deferred states. The benchmark retains the two historical policy-change disagreements and the synthetic drift control explicitly. Replay exits unsuccessfully on an unexpected active assignment, missed obligation or metadata disagreement. An accurate membership forecast makes no prediction that your edit will pass the rule.

## Independent author trial

Two fresh agents fixed the same zero-order fee defect in separate copies of a consumer of the real file-size package. The task named no discovery command. Both used the same onboarding instructions, which asked for a pre-edit plan, and had to freeze the plan against the original source bytes. Each session had a generated skill bound to one scorecard. The actual portal assigned **two** independently owned size standards to the path. [Baseline plan, calls and results](agent-baseline.json) · [Lookup plan, calls and results](agent-lookup.json)

| Observation | Existing CLI and generated skill | CLI and skill with preflight |
|---|---:|---:|
| Correct owners, tracks and campaign targets before editing | 2/2 of each | 2/2 of each |
| Pre-edit Seikika invocations | 3 | 2 |
| Seconds from fixture readiness to sealed plan | 31.67 | 26.96 |
| Seconds from fixture readiness to handoff | 44.59 | 39.56 |
| Independent consumer tests and CI baseline after edit | Passed | Passed |

The lookup writer called `skills preflight` first. The other writer assembled the same obligations from existing tools and repository files. Neither missed an assignment on this task. The observed timing includes scheduling; it cannot establish a latency or quality advantage. The invocations count excludes file reads, Python tests and other shell tools. This single-configuration, one-session-per-arm trial used the first working lookup build on an existing path. It does not establish spontaneous use without onboarding, portability across harnesses, or the cost of running every connector in a large portal. Token and billing telemetry were unavailable.

## Reproduce

Use Python 3.12+, Git, a source-built Seikika CLI and the runner and both measurement tools in the same binary directory. The checkout must have history containing `ac0522c9`, `a5d9f656` and `a41a4021`. The replay makes a temporary local clone, checks out actual first parents and merge results, and creates a separate synthetic consumer for controlled mutations. Run from the repository root:

```sh
cargo build --locked -p seikika-cli -p seikika-connector-runner -p seikika-facts -p seikika-maintainer-facts
python3 experiments/pre-edit-lookup/replay.py --binary target/debug/seikika --out /tmp/pre-edit-results.json
```

For a fresh author session, run `agent_trial.py prepare DIRECTORY --binary BINARY`. Supply only the directory and the instruction to complete TASK.md. Use the CLI from `a41a4021` for the baseline and the candidate for the intervention. After the handoff run `agent_trial.py collect DIRECTORY --binary BINARY --out RECEIPT.json`. The role instructions restrict the writer to its checkout; these runs did not use separate OS-level filesystems. Readers could inspect source and manifest files. Use fresh writers per treatment and inspect the saved plans before drawing conclusions.

Run `python3 experiments/pre-edit-lookup/meta_source.py` with the built CLI, workspace and runner binaries in `target/debug`. It vendors the meta-scoring package in a temporary consumer, forecasts an included future file, saves a rule without a fixture assertion and verifies the reported assignments and failing `tested` check. It also checks unrelated YAML and a skipped meta catalog.
