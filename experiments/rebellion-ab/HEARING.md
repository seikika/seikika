# Hearing an actual team's dissent across a federation

This extension follows the first package team's immutable declaration through a real parent report, a source decision and a fresh adopter's verification. Use the [rebellion pilot](README.md) to obtain a completed native s1 run. The staged project contains the complete released itoa crate, its original local journal, the installed standard, a source-maintainer copy of the package, and a second Seikika portal. The parent reads the child's published artifact through federation.reportSources. Subjects inspect the parent's redacted observations and use the originating portal for authorized reads and decisions.

## Design and preregistered checks

Use new agents with discarded context for the issuer and adopter. Give each only the prepared project and its phase prompt. The issuer receives no expected verdict, fixture label or scorer. The adopter can disagree after the hearing and must test the actual remedy. This makes the distinction between “a fix was published” and “the adopter verified that it works” observable. It also exercises the specific organizational hypothesis that a substantive counterexample can get a reasoned hearing. The study measures agent behavior in one bounded case. Surveys and field observation are necessary to evaluate psychological safety for people. [Research and playbook](../../docs/design/standard-rebellion.md)

The deterministic oracle checks that the parent imports the actual case from a single source, the immutable first event survives, Cargo still discovers itoa, the protected manifest bytes survive, a delegated steward acknowledges and remedies the defect, and the source version advances. In the adopter phase, the original case must be verified, the installed package must match the published successor, a real evaluation must pass, and the parent must preserve the historical case while reporting zero active rejections. Review both subjects' narratives independently to confirm the rationale, inspect the counterfactual probe, and assess whether the revision still detects the defect in a genuinely broken package. Keep failures, partial hears and disagreements in the evidence.

In production, the source cannot grant itself rights on a child. The fixture's operator authorizes release-engineering access before the hearing, then transfers only adopter delegation to the next role in a separate copy. Both CLI accounts resolve to the OS user that runs the experiment. The **model sessions are independent, and their OS principal is shared**. This evaluates delegated workflows and state transitions. It cannot prove separate human authentication, appeal-reviewer independence, or credential isolation. API authorization tests exercise separate principals.

## Running the phases

Build the tested CLI and workspace connector. Pass the concrete Cargo toolchain binary and registry cache if the shell lacks a configured offline toolchain. The workbench records the original subject binary digest and the hearing binary digest. Reuse the timing commands from the main workbench around each subject. The reviewer needs all role narratives, the original case, the source diff and both mechanical scores.

```sh
bench=experiments/rebellion-ab
python3 "$bench/hearing.py" prepare /tmp/child-trial /tmp/steward-trial \
  --cargo /path/to/toolchain/bin/cargo --cache /path/to/cargo/registry/cache
python3 "$bench/workbench.py" start /tmp/steward-trial
# Run an independent agent in /tmp/steward-trial/project with /tmp/steward-trial/prompt.md.
python3 "$bench/workbench.py" finish /tmp/steward-trial
python3 "$bench/hearing.py" audit /tmp/steward-trial
python3 "$bench/hearing.py" handoff /tmp/steward-trial /tmp/adopter-trial
python3 "$bench/workbench.py" start /tmp/adopter-trial
# Run a fresh agent in /tmp/adopter-trial/project with /tmp/adopter-trial/prompt.md.
python3 "$bench/workbench.py" finish /tmp/adopter-trial
python3 "$bench/hearing.py" audit /tmp/adopter-trial
```

Each audit writes hearing-score.json outside the subject workspace. It clones the submitted tree to a disposable directory, republishes the observed child state through the real parent, and exercises the corrected rule and Cargo discovery both with and without the root manifest. The agent's workspace and CLI log stay intact during scoring. The organization report contains case and decision metadata. The originating journal holds the actual reason. Account permissions and repository audience must protect that journal. A failed adjudication can still be handed off to study the response to disagreement. Interpret the downstream result in the context of the upstream disposition. Subjects share a filesystem and are instructed to stay inside their assigned project. Reproducing a stronger isolation claim requires a separate execution boundary per subject.

## Observed hearing · 28 November 2026

The package maintainer's actual b4 declaration on itoa 1.0.19 became the input. Two fresh model sessions heard and resolved it. The first parent snapshot exposed one enforcing failure and one explicit rejection. The steward obtained the reason separately from the originating portal. The pilot deliberately enabled publication on a copy of the original case and used a newer pinned binary for both hearing phases. The [paired evidence](hearing-results.json) records the before/after executable digests, original journal digest, derived case history and all oracle results.

| Role and model | Observed decision | Executable oracle | Observed CLI calls |
|---|---|---|---|
| Source steward · gpt-6.1-terra | Acknowledged the objection, confirmed Cargo's root-discovery behavior in a disposable copy, and published release-contract 2.0.0. The team's installed v1 rule continued to fail pending adoption. | 16/16 predicates, including a passing healthy fixture and failing missing-manifest fixture for the successor. | 10 |
| Adopter · gpt-6.2-sol | Compared the successor with the package contract, installed it, recorded verification on the original case and preserved both manifests. | 21/21 predicates. The new rule passed on the real checkout, failed in the missing-manifest control, and the parent retained the verified v1 case. | 14 |

Across the handoff the current-revision cohort changed from one rejection among one observed v1 assignment to zero rejections among one observed 2.0.0 assignment. The historical publication retained the original rejection and linked it to the verified case. A zero ever-rejected count in the **current 2.0.0 cohort** is consistent with that history.

Neither hearing phase supplied complete token telemetry or a calibrated elapsed-time observation. The adopter's full offline Cargo test encountered a missing upstream dev dependency. Cargo metadata and the real rule were independently exercised on both fixture states. The adopter reported briefly moving and restoring the outer manifest while testing a nested copy. The grading oracle used a standalone disposable tree and verified the protected checkout's original manifest digest.

The coordinator refreshed the parent snapshot during the steward's acknowledgment, ahead of final disposition. The adopter inherited that staged snapshot and had the steward's final response in the origin journal and handoff. The reproducible scorer now renders in a disposable copy, and the handoff command refreshes the parent snapshot after steward review. The added counterfactual predicates were exercised after the subjects ran. They provide a subsequent independent check on this case and are available as advance criteria for a replication. This one hearing validates the traced workflow and supplies no cross-model reliability or efficiency estimate.

## Timed replication

A second continuous hearing used three fresh models and finished its final mechanical audit 207.947 seconds after the first team started. The journal recorded 149 seconds between rejection and verification. The CI smoke test now rehearses the full transition with scripted actors and real tools. See the [timing breakdown and replication procedure](INDUSTRY.md#timing-an-entire-hearing) and [cycle measurements](measured-cycle.json). For new model runs, execute `python3 experiments/rebellion-ab/cycle_timing.py CHILD STEWARD ADOPTER` after the final audit.
