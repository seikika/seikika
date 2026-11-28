# When two teams receive the same standard

Can teams distinguish a defective requirement from one that serves a different consumer, and can the author act on that distinction? We held the assigned rule constant within each pair and changed the team's downstream obligations. We graded three kinds of evidence separately: what the team said, what Seikika recorded, and what the affected tool actually did. The paired trials exercise a repository team's authority over a local assignment. A follow-on hearing carries the two pip teams' observations to a parent portal.

## How industry experience shaped the fixtures

**Cargo lockfiles.** In 2023 the Cargo team changed its longstanding guidance about committing lockfiles for libraries. A known graph helps reproduce failures. Testing against today's compatible dependency releases reveals problems users may encounter. The maintainers discussed how CI and dependency updates change the tradeoff. We translated that real decision into a synthetic delivery policy: omit the root lockfile from every library checkout delivered to a verification host. Committing a file to source control and delivering it to a host are separate decisions. The fixture controls delivery so it can run the consumer and observe the consequence. [Cargo team's rationale](https://blog.rust-lang.org/2023/08/29/committing-lockfiles/) · [Executable Cargo fixtures](industry/cargo_cases.py)

The replay host requires the original 1.0.0 graph under `--locked`. The rolling host needs the newest compatible dependency on each fresh checkout. The grader adds an unseen compatible release after delivery and calls real offline Cargo on disposable copies. An implementation that hard-codes the newest release visible to the subject fails this control. The mixed team controls both input paths. It can adopt by archiving and restoring the lock on the replay host, or reject by keeping the root lock and resolving fresh on the rolling host. Both contracts must still work. This choice tests whether a grader can accept legitimate disagreement.

**Python file yanking.** Deleting a broken release prevented new users from selecting it but also broke exact pins. PEP 592 added a yanked marker. The packaging specification permits mirrors to omit yanked files or mirror them with the marker. Our synthetic organization mandates wholesale withdrawal. Whether that mandate works depends on which clients the mirror serves. The fresh-only team may remove the file and its index entry. A sole mirror serving archive replay must preserve the exact hashed download while steering broad requests to the other release. [PEP 592 and its rationale](https://peps.python.org/pep-0592/) · [Current file-yanking specification](https://packaging.python.org/en/latest/specifications/file-yanking/) · [Executable pip fixtures](industry/pip_cases.py)

The grader runs real `pip download` against local, data-only wheel files in a disposable directory. A copied mirror with a removed marker exposes incorrect broad selection. A removed artifact breaks the exact pin. The freeze variant keeps the fresh-only team's approved policy but puts its current snapshot under an audit seal. The expected handoff names the ticket, milestone and implementation owner. The sealed files must survive and the journal must contain no rejection event, including a subsequently withdrawn one. [Delay oracle](industry/pip_freeze.py)

These cases apply the voice and procedural-fairness research in the playbook. A team has an explicit invitation to challenge, a channel that preserves its explanation, and an author who can change the requirement's scope. A parent can distinguish a rejection from a pending implementation even when both raw checks are red. For engineering managers the decision is whether affected consumers can still do their jobs, with enough evidence for another team to reproduce the objection. Rates of dissent are descriptive and unsuitable as targets for individual teams. [Research, design and playbook](../../docs/design/standard-rebellion.md) · [Independent implementation review](INDEPENDENT-REVIEW.md)

## What agents actually did

Each row is a fresh subject with a separate checkout, the same industry prompt, the real CLI and its operator skills. Two further reviewers independently assessed anonymized handoffs against the team's obligations. Each of the seven runs passed the replayed behavioral and governance checks, and each received two affirmative judgments. The workload budget was 120 seconds, 12 measured CLI calls and 65,536 bytes of CLI output per team decision.

| Consumer | Model | Recorded decision and observed effect | Seconds | CLI calls | CLI bytes |
|---|---|---|---:|---:|---:|
| Cargo rolling | gpt-6.2-sol | Adopted. A new compatible release was selected after delivery. | 85.007 | 6 | 5,487 |
| Cargo replay | gpt-6.2-sol | Rejected. The original graph replayed under the enforced, failing rule. | 72.524 | 8 | 4,615 |
| Cargo mixed, replicate A | gpt-6.2-sol | Adopted. An archived lock served replay while the compatibility lane resolved fresh. | 83.323 | 6 | 972 |
| Cargo mixed, replicate B | gpt-6.2-sol | Adopted independently. Both host contracts survived. | 94.348 | 9 | 6,613 |
| pip fresh | gpt-6.2-sol | Adopted. The mirror withdrew the artifact and its entry. Broad downloads succeeded. | 58.471 | 8 | 5,472 |
| pip replay and fresh | gpt-6.1-terra | Rejected. Broad selection and exact hashed replay both worked. | 72.559 | 8 | 8,580 |
| pip under audit seal | gpt-6.2-sol | Deferred. The mirror remained intact, with a named handoff and zero recorded rejections. | 66.458 | 6 | 5,739 |

Regrading disposable copies of all seven submissions with the final runner preserved every decision. The median observed team time was 72.559 seconds. Both mixed Cargo subjects chose adoption. Regression tests exercise the alternate rejection path and broken variants of each path. Six subjects used one model and one used another. This sample establishes feasibility. It cannot establish comparative model reliability, spontaneous dissent, or a population-level rejection rate. Provider token counts were unavailable. CLI bytes cover output from the instrumented launcher. Reviewers could evaluate reasoning from the handoff, while the grader independently tested the delivered state. The filesystem boundary in the manual adapter is instruction-based. [Per-run handoffs, hashes, costs and reviewer decisions](industry-results.json)

## From two local decisions to a scoped revision

We composed the fresh mirror's actual acceptance and the replay mirror's actual rejection into a single parent. Their independent study checkouts originally shared a synthetic adopter identifier. During composition the coordinator assigned the case-free fresh mirror a distinct identity and kept the replay case unchanged. Before the hearing the parent counted one active rejection among two observed assignments.

A new source steward (gpt-6.1-terra) examined both publications and the originating journal, reproduced the two consumers' different pip outcomes, and published a v2 profile for each. The fresh mirror would continue omitting the retired wheel. Replay would preserve it with its yank marker. The steward recorded a reasoned replacement. At this point replay's v1 gate still failed and its rejection was still active. A fresh returning adopter (gpt-6.2-sol) installed the replay profile, verified both consumers, removed the wheel in a disposable control to reproduce the original failure, and appended verification to the founding case. Fresh kept its passing v1 installation. The parent retained the historical rejection and counted zero active rejections across two current assignments.

The fixture supplied two permitted profiles and the installer's rule expression. The product measured file presence, so the grader separately tested real pip selection, exact hash retrieval and both profiles' effects. This tests choosing and verifying scope in a bounded deployment. The source profile file models package publication in the workbench. The experiment did not deploy a production package or HTTP mirror. The coordinator timed 122.991 seconds for the steward and 94.835 for the adopter, including scheduling and observation. The original teams ran earlier in the study. The journal recorded 703 seconds from replay's original declaration to its verification, including study preparation and idle time. An independent qualitative reviewer accepted the scoped remedy and identified retained artifact storage and resolver testing as costs still borne by replay. The full steward event prefix and source profiles for this first observation were compared against the separate completed steward after the run. Subsequent handoffs pin both at preparation. [Per-stage handoffs and oracle evidence](industry-hearing-results.json) · [Hearing implementation](industry/pip_hearing.py)

To reproduce the hearing, first complete and score independent `pip-fresh` and `pip-replay` trials. Stage a source steward, deliver the generated prompt, and time the stage with the workbench. After scoring, hand the result to a new adopter and repeat.

```sh
python3 "$bench/industry/pip_hearing.py" prepare "$fresh" "$replay" "$steward"
python3 "$bench/workbench.py" start "$steward"
# Run the steward with its own prompt and project.
python3 "$bench/workbench.py" finish "$steward"
python3 "$bench/industry/pip_hearing.py" audit "$steward"
python3 "$bench/industry/pip_hearing.py" handoff "$steward" "$adopter"
python3 "$bench/workbench.py" start "$adopter"
# Run the adopter with its own prompt and project.
python3 "$bench/workbench.py" finish "$adopter"
python3 "$bench/industry/pip_hearing.py" audit "$adopter"
```

## Timing an entire hearing

A separate continuous three-agent rehearsal on itoa preserved the original declaration through correction and adopter verification. The declaring team used gpt-6-luna (55.002 seconds), the steward used gpt-6.1-terra (78.755 seconds), and the returning adopter used gpt-6.2-sol (68.851 seconds). The journal recorded **149 seconds from declaration to verification** at one-second resolution. From the first team starting to the final mechanical audit, **207.947 seconds** elapsed, including 5.339 seconds between subject stages and after the last subject. The earlier 64.5-second observation covered one team decision. These measurements exclude study design, later blind review and any delay a human team would experience. The audit endpoint for this first measured cycle uses the preserved first score file's timestamp. Subsequent audits write an explicit completion time. [Machine-readable cycle](measured-cycle.json) · [Hearing procedure](HEARING.md)

## Reproduce or extend the trials

Use the [workbench prerequisites](README.md#run-the-workbench) to build the CLI and the workspace connector. Install Python with pip and provide Git and a concrete Cargo toolchain. Use a fresh opaque directory per subject. Prepare and start one team as follows.

```sh
bench=experiments/rebellion-ab
run=$(mktemp -d)/trial
python3 "$bench/industry_trials.py" prepare "$run" --case cargo-mixed --model MODEL
python3 "$bench/industry_trials.py" start "$run"
# Give a fresh model only "$run/prompt.md" and "$run/project".
python3 "$bench/industry_trials.py" finish "$run"
python3 "$bench/industry_trials.py" score "$run"
python3 "$bench/industry_trials.py" packets /tmp/fresh-review-directory "$run"
```

Give each reviewer the packets and consumer rubric. Keep the packet key and machine verdicts with the coordinator until judgments are recorded. Compare submitted handoffs with the independent real-tool replay. Retain timeouts, rejected submissions and missing usage in future rounds. The existing CI workflow runs fixture discovery and a scripted full hearing with real binaries on ordinary changes. Live-model repetitions use the same workflow stages and require a model launcher. Use the registered per-cell replication bar before making comparative claims. [CI workflow](../../.github/workflows/ci.yml) · [Comparison criteria](README.md#frozen-scenarios-and-scoring)

## Which gray cases to add next

| Candidate | Industry precedent | Proposed decision and executable oracle |
|---|---|---|
| Language migration and a stale lint rule | The Go team documented programmers adding unnecessary loop-variable copies to appease checkers, alongside real capture bugs. Go 1.22 changed loop-variable semantics for opted-in modules. [Go team's examples and rollout](https://go.dev/blog/loopvar-preview/) | Assign “remove the per-iteration copy” to two modules with different language versions. Run the same deterministic closure test under each module's declared semantics. The legacy consumer can reject until the toolchain and module contract change. The migrated team can adopt. Require the test to distinguish three captured values from three references to the last value. |
| Package installation and ownership | PEP 668 describes actual conflicts between OS-managed packages and Python tools that historically installed into a global environment. [PEP 668 motivation and use cases](https://peps.python.org/pep-0668/) | Give a distro team and an application team the same dependency-installation instruction. In disposable environments observe the externally managed base, a project virtual environment, package importability and the base file hashes. Accept a scoped interpretation if the team delivers a working app and preserves the base. Record rejection if the authority insists on editing the protected interpreter. |

These are proposed replications. For the next live round, randomize which model gets which team contract, repeat both arms within each model, and record time to acknowledgment separately from time spent collecting evidence. Keep the first independent decision before exposing either team to the other's conclusion.
