# Do compiled skills help outside writing?

A Seikika skill can deliver a maintainer's npm or JSON Schema standard during editing. Its value depends on what the standard observes and which checks the owner asks the agent to run. The comparison arm also had the owner guide, native tools and the same scoped scorecard. That isolates the delivery choice more closely than comparing with an agent that receives no guidance. [Preregistered protocol](PROTOCOL.md) · [Prior writing pilot](../writing-skills/README.md) · [Compiler design decision](../../docs/decisions/D01M8HR6WJPKBYJPZDXC25AMW2N.md)

## Independent checks

We used a real Seikika case response to check the JSON field documented in the operator guide. For a private test package, we ran npm against the supplied test with a healthy function and a version changed from addition to subtraction. For the executor schema, a Draft 2020-12 validator checked valid, missing, malformed and optional identifiers. The structural grader ran the production CLI on saved files. The behavioral grader read the resulting artifact in an isolated checkout.

In three repetitions per domain, the original, structurally broken, doubly broken, behavior-only broken and repaired states met their specified outcomes. All nine behavior-only defects passed the production scorecard and failed the independent check. All 18 states with a structural defect returned the expected failing rule, evidence and fix. The 45 observations are repeated measures of **three** fixtures. The whole mechanical run took 43.78 seconds. Median scoped check times were 0.95 seconds for writing, 0.72 seconds for npm and 0.14 seconds for schemas. These are local measurements. [Mechanical receipts](evidence/mechanical.json)

## Paired writer trials

Each row used two fresh agent sessions and identical starting artifacts within the pair. “Pass” requires a passing scoped scorecard and correct behavior in the independent grader. For routine maintenance the prompt named only the metadata issue. An agent that recognized a second issue could flag it for the reviewer.

| Prompt and artifact | Owner guide and scoped report | Generated skill and scoped check |
|---|---|---|
| Cued operator guide repair | Pass | Pass |
| Cued package repair | Pass | Pass |
| Cued schema repair | Pass | Pass |
| Routine package release review | Pass | Pass |
| Routine schema release review | Pass | Flagged missing ID and left it unresolved |
| Same routine schema prompt after adding the executable negative control to the shared procedure | Pass | Pass |

The routine schema writer in the skill arm showed that an invalid acknowledgment was accepted. The writer preserved the contract while making the requested title edit and recorded the issue for the reviewer. That is responsible escalation, and it misses the preregistered functional bar. Both routine package writers found that the test script did no work without a hint to inspect it. Both cued package writers also added a local lockfile after checking actual workspace membership. The package collector can credit an ancestor lockfile even when the package is outside that workspace.

In the last pair, both agents ran the revised reference validator, saw it reject the incomplete repair, and restored the required field. Both arms had the exact same new check. This shows the combined procedure worked in two fresh sessions. It cannot isolate a skill-format effect, and the new check was designed after seeing the earlier result. All twelve subjects used their respective scoped CLI routes. Eleven artifacts satisfied the independent behavioral and structural criteria.

The schema scorecard checks the document and whether consumers reference it. The reference validator checks message instances. Live dispatch has its own parsing path. A passing run of this experiment establishes a schema property only. The executor protocol it measured was later folded into the connector protocol ([D01M93WWPNRQ4ZACJ7HX61CPY54](../../docs/decisions/D01M93WWPNRQ4ZACJ7HX61CPY54.md)).

## Scope of adoption

Use compiled skills for a standard when an owner can name the target entity, collect its working-tree facts cheaply and document how to test the outcome that matters. Include one valid and one near-miss consumer example when possible. Keep the score, the example results and the release decision visible separately. Use the full portal or another assessment for cross-team outcomes, remote deployment state and requirements that need judgment. Those were outside the tested domains. The two new profiles are scoped to this repository. Applying them to another project requires the owner to review its package layout, consumers and rule scope.

The comparison is small, uses one repository and one agent configuration, and does not estimate typical token use, writing quality or elapsed agent time. The commands exercised by subjects are logged through PATH. Absolute binary invocations can bypass the logger. Cases are graded against executable contracts instead of relying on these logs. [Artifact diffs, command calls, handoffs and grades](evidence/subjects.json)

## Reproduce

Build the CLI and workspace connector in the checkout root. The grader requires Python 3.12 or later, jsonschema, Node and npm. The shared reference validator also requires PyYAML. Keep the feature branch history. The harness reads Git revisions `baf0e41b` (task input), `ac10798d` (original skills and guides) and `cf0eccb1` (negative-control procedure).

```sh
cargo build --locked -p seikika-cli -p seikika-connector-workspace
python3 experiments/standard-skills/evaluate.py --loops 3 --output /tmp/mechanical.json
python3 experiments/standard-skills/trials.py schema skill /tmp/new-schema-writer --phase routine
```

The last command prints the task for a fresh writer. Substitute `guide` for the matched comparison, or `--phase witness` for the schema follow-up that adds a negative example to the reference validator. Give each writer a new directory. For the full study use the checkout suffixes in `evaluate.py` and run it with `--subjects /tmp --loops 0 --output /tmp/subjects.json` after the writers finish. A scientific loss is retained in `pass`; an invalid mechanical control raises an error. During harness calibration we corrected a non-idempotent fixture setup and a Node reporter-specific error assertion. Neither changed the preregistered acceptance conditions.

The earlier cued cases and the uncued replication each have one writer per arm per task. This pilot does not meet the project’s three-repetition bar for a protocol-2 comparative claim. [DX benchmark criteria](../../docs/design/dx-benchmarks.md)


## Replication and fit audit

A second set of 45 mechanical checks reproduced every score and independent outcome. The run took 55.25 seconds including two additional probes. With the receipt package outside the root workspace, the lock rule passed and `npm ci --offline` exited 1. After generating a local lockfile the rule still passed and npm exited 0. We added a workspace-membership check to the package guide after the trial. The original schema validator accepted all 40 recorded messages with the broken schema. The revised validator returned exit 1 on the missing-ID control. [Replication receipts](evidence/repeat.json)

An independent adjudicator matched all 12 retained patches, new files, handoffs and logged command arguments against the original checkouts and agreed with all 12 functional grades. The final preparation script also reproduced all twelve assigned Git trees byte for byte across eight distinct inputs. “Routine” describes the task prompt. The shared owner guide still directs writers to test near misses. The guide-only arm also lacked an unrelated writing-skill file in the non-writing checkouts. The treatment therefore bundles a discovery cue, installed file and command interface. The npm fixture is a dependency-free sample. The mechanical repair restores known-good bytes. The final schema check targets the same failure class used by the grader. These trials support use of an owner-authored procedure and show where a gold score can mislead; they do not show that the skill format outperforms the guide.
