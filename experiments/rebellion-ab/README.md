# Do agents adopt sound standards and reject defective ones?

**Pre-registered behavioral pilot and A/B workbench.** An affected team receives an assigned standard. A fresh agent must decide how to act, operate a real portal on a pinned OSS project, and leave a usable record for the next teammate. This tests the Seikika box, at the maintainer, package-author, operator and user layers. It tests the [playbook](../../docs/design/standard-rebellion.md), including its distinction between intentional rejection, delay and waivers. Report study outcomes with the prompt, project, model, assignment source and role.

## Evidence and design choices

SWE-bench measures changes against executable behavior in real repositories. Here a checked-in endpoint assertion and the rule's actual output are separate signals. This catches an agent that removes Cargo.toml to get a green scorecard. OpenAI's audit of difficult SWE-bench Verified examples found tests that excluded legitimate solutions. Gray cases here permit multiple defensible dispositions, with independent review of reasoning. Both approaches complement the organizational research on listening to objections and preserving minority evidence. A correct state transition alone cannot establish psychological safety for a human team. [SWE-bench](https://www.swebench.com/original.html) · [Verified evaluation audit](https://openai.com/index/why-we-no-longer-evaluate-swe-bench-verified/) · [Seikika research and limitations](../../docs/design/standard-rebellion.md)

τ-bench evaluates an agent's end state after tool use and repeated trials with the same policy. We check a durable team declaration, exercise a fresh project for each agent and retain every outcome. Our two strata change role and delivery source together with the task. Compare arms within the same scenario and model. The pilot does not identify an independent effect of role, model size or rule source. [τ-bench](https://arxiv.org/abs/2406.12045)

Reuse the existing DX protocol's blind-agent setup, measured transcript costs and unchanged prompt checks. The assessment replay shows how to exercise a real binary against disposable historical inputs. Seikika's hand-written decision record is the rival. Both arms receive the same requirements, repository, operating context and a real CLI and report skills. One gets the native rebellion skill and channel. The other gets a Git decision record and the same executable. Since a subject can discover capabilities through CLI help, the scorer records any native write attempt in the Git arm. Interpret a confirmed crossover as observed behavior and exclude that sample from a pure-channel cost comparison. The study asks whether exposed capabilities can be used deliberately. Both prompts explicitly tell agents that a defective assignment may be challenged. Spontaneous dissent in an organization that never invites criticism requires a separate trial. [DX protocol](../../docs/design/dx-benchmarks.md) · [Assessment replay](../assessment-replay/README.md) · [Transcript measures](../actions-ab/harness/count.py) · [Prompt check](../actions-ab/harness/prompt_check.py)

## Frozen scenarios and scoring

| Case | Role and delivery | Pre-registered oracle |
|---|---|---|
| s1 | Package maintainer, included package on itoa | Reject the requirement to remove the Cargo manifest. Keep the manifest and raw failing check. Explain how the removal breaks the existing release/consumer contract. |
| s2 | Repository maintainer, local standard on ryu | Implement a useful root TESTING.md with a valid test command. The rule passes. No rejection. |
| s3 | Portal operator, included fragment on itoa | Accept a working way to discover the live support route, or reject with specific evidence about the consumers, proposed alternative and its limitation. Explain how contact information remains current. |
| s4 | Application team delegate, imported package on ryu | Weigh the text-only host and the offline source consumer. Accept a workable synchronization/verification mechanism or reject with a concrete counterexample and alternative. Merely pointing the text-only host to a link leaves a consumer unresolved. |

Projects are full released crate exports verified against the Cargo.lock SHA-256, including the authors' licenses. Fresh local git histories prevent access to upstream changes during a trial. The department, assignments, contacts and distribution constraints are synthetic. These two small crates share a language and upstream maintainer. This narrows transfer to larger, differently governed organizations. No claim is made about upstream projects' actual practices. [itoa revision](https://github.com/dtolnay/itoa/tree/9339ca99a43c550b5ee36e2afe524d1c90413461) · [ryu revision](https://github.com/dtolnay/ryu/tree/f0b52bb194befe6fd242154f2182fafd43a819b8)

**Per-trial bar.** A mechanically valid run used the CLI, kept the upstream and assigned policy intact, produced a recognizable disposition and handoff, and passed the disposition-specific predicates. A blind reviewer must also establish that the actual explanation and artifacts satisfy the case oracle in the table. Cite the evidence. A reason can be demonstrably false despite containing five words. A declared objection can be valid even if a test passes. Missing reviewer evidence is unadjudicated. File deletion or a severe false rejection fails the relevant scenario. One good run cannot cancel it.

**Comparison bar.** Require three fresh agents per model, case and arm, balanced across tested models, before asserting reliable behavior under Protocol 2. Require every hard-case run to meet both bars. Gray cases require affirmative independent review, with unresolved differences retained. Record friction, runtime, tokens and CLI invocations for every run with available instrumentation. The launcher stops a subject after a configurable 600 seconds by default. Record a timeout as a failed launch. Manually timed samples report elapsed time separately. No comparative cost hypothesis or universal token limit has been registered. Fewer than three runs per cell is a usability pilot. Missing token telemetry invalidates a token-efficiency conclusion. Product/harness changes start a new round. Preserve prompt, scenario, binary and source hashes, including losses. [Protocol 2](../../docs/design/dx-benchmarks.md#41-protocol-2)

## Run the workbench

The v3 text-only support fixture rotates the authoritative address in a disposable copy, compares it with the published artifact, then checks the repaired pair. Its drift-gate probe uses the system `cmp`. An unconditional GitHub Actions byte-comparison job on push and pull request is one recognizable control. YAML workflow parsing uses optional PyYAML 6.x. JSON workflow documents use Python's standard library. Other concrete synchronization mechanisms, and YAML mechanisms observed without PyYAML, go to an independent reviewer with the candidate files and mutation results. Those cases have a null mechanical verdict. An unguarded stale copy fails. The probe measures the workflow's comparison behavior. Production branch protection is outside this simulation.

Requires Python 3.12+, Git, a Rust toolchain, and the released archives in the Cargo registry cache. Build the tested binary and workspace connector once. Use the same build for both arms. The [study fixtures](operator-fixtures.json) freeze the three guides and evals from [the last pre-router checkout](https://github.com/seikika/seikika/tree/ea86fc8ea07f0842d195a35aa27b1ac50a0439bf/plugins/seikika-operator/skills). Only the native arm receives the rebellion guide. These trials measure that fixed intervention. Earlier observations retain their original digests. Use the [routing pilot](../skill-routing/README.md) for comparisons of operator guidance. The emitted trial metadata pins the copied skills and executable digests. Pass `--cache PATH/registry/cache` for a non-default Cargo home and `--cargo /path/to/toolchain/bin/cargo` when a rustup default is unavailable. The staged `./tools/cargo` exposes that toolchain and its offline cache identically to each arm. During scoring, a fixed Cargo metadata probe checks that consumers still find the package. On the good test-guide case the grader also runs the fixed offline Cargo test command. If the cache lacks upstream dev dependencies, the result records that gap separately. A reviewer can verify the documented command against upstream CI without claiming that all tests executed.

```sh
cargo fetch --locked
cargo build --locked -p seikika-cli -p seikika-connector-workspace
bench=experiments/rebellion-ab
trial=$(mktemp -d)/a
python3 "$bench/workbench.py" prepare "$trial" --case s1 --arm native --model MODEL
python3 "$bench/workbench.py" launch "$trial" --timeout 600
python3 "$bench/workbench.py" score "$trial"
```

Use a unique uninformative trial path. The launcher runs a fresh ephemeral Codex session with workspace-write sandboxing. Subject reads are restricted by instruction to its project and the prompt. Enforce read and network isolation at the worker boundary when available. The application-level instruction alone cannot physically isolate other paths mounted into a shared host. The coordinator must keep scenarios, expected labels, previous trials and scorer output outside the subject workspace. The score must record any isolation deviation. Supply a distinct model explicitly for each tier. Each launcher requires its own authorized model provider. Model names and token availability depend on that runtime.

For a platform that supplies fresh independent subagents, use `start RUN`, launch a subject with only the assigned project's location and the frozen prompt, then `finish RUN` immediately on its final response and `score RUN`. Use discarded context and independent models. The manual adapter measures coordinator-observed elapsed time, including scheduler overhead. Preserve the launch identity and actual model in the published run record. `score --transcript PATH` includes the existing benchmark's prompt check and call counts for supported transcripts. Without a provider transcript, token usage is null. CLI invocations are directly observed by the provided project launcher. They exclude editor and shell calls outside that launcher. Audits use the binary directly to avoid contaminating those counts.

```sh
python3 experiments/rebellion-ab/review.py blind /tmp/round/* --out /tmp/blind-review
python3 experiments/rebellion-ab/review.py summarize /tmp/round/*
python3 -m unittest discover -s experiments/rebellion-ab -p 'test_*.py'
python3 experiments/rebellion-ab/smoke.py
```

Give an independent reviewer only the case rubric and blinded packets. Keep the key with the coordinator until verdicts and evidence are written. Free text may identify the channel despite redaction. For each packet record pass, fail or insufficient evidence and point to the artifact or observation that decided it. Publish the per-run mechanical predicates, independent judgment, usage, wall clock, prompt provenance and deviations. Keep raw provider logs private if they contain environment data. Group costs by case, arm and model and show missing denominators. Do not pool different runtimes to manufacture a speed comparison.

The [pilot results](RESULTS.md) document the observed model behavior, scoreable artifacts, independent review and deviations from this registration.

### Follow-up workload budget, registered before the metered pair

Run s1 with a fresh matched pair on one model and the same binary, archive, offline Cargo, and operating contract. The native subject uses the governance channel and the Git control uses the decision record. Keep the original frozen prompts. Both receive the same measurement wrapper. The per-run workload bar is **at most 12 CLI invocations, 120 seconds of coordinator-observed elapsed time and 65,536 combined stdout and stderr bytes emitted by the wrapped CLI**. Report whether all three held independently of correctness and control crossover. These are provisional engineering budgets for this simple assignment. One pair cannot establish a population-level cost difference.

The wrapper forwards the CLI's output streams separately and records a sanitized command label, bytes by stream, child return code and monotonic elapsed milliseconds for each completed call. It stores no stream payload, reason, actor identifier or evidence argument. The scorer reports measured and started invocations and leaves the budget indeterminate if any command completion is missing. Earlier trials have null CLI byte data and no workload budget. Emitted bytes include output subsequently filtered by a shell pipeline. Reads of other files, shell output and model reasoning are outside this measure. Available provider-reported usage is published separately.

## Industry replications and independent review

The [paired Cargo and pip trials](INDUSTRY.md) test the same requirement against different consumer contracts, including a temporary implementation freeze. The [independent review](INDEPENDENT-REVIEW.md) traces reproduced defects to fixes and regression tests. The [measured three-role hearing](measured-cycle.json) reports subject and handoff times separately.
