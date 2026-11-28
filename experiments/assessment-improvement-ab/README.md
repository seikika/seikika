# Assessment improvement benchmark preflight

Maintainer SDLC. This preflight exercises the handoff portion of the [benchmark design](../../docs/audits/assessment-improvement-benchmark.md). The scored DX round uses fresh agents, held-out repairs, and independent adjudication. The local preflight compares executable fixture adapters and measures their handling of one transport boundary.

## Pilot 1 registration

Build the file-based handoff before procuring reviewer capacity. The candidate requires matching clean checkout trees at issue and return. The fixture includes a timely review, stale subject, changed rubric, conflicting contributor, unknown and duplicate assignments, malformed verdicts, a partial return, and an unrelated tree change. The positive cases are valid choices under the review policy. The unrelated tree change is the interoperability probe.

Run three adapters with the same synthetic subjects, versions, receipt mutations and oracle. The native arm compares plain JSON records from a checklist. The composed arm uses the existing CSV exporter and a scripted join. The Seikika arm calls the new issuance and intake commands. Collect disposition, wall time, output bytes, exit status, and the adapter's raw output. Fixtures stand in for reviewer decisions in all three arms. Use the run to validate instrumentation and identify dropped valid cases. Require zero invalid or conflicting returns staged and zero lost valid returns. Record any failures before changing the design.

## Pilot 2 registration

Retain the first corpus and exercise both an unrelated commit and a cited-evidence edit in a disposable Git repository. A return across a changed tree should be ready only when Git proves the original assessment, destination review, original citations and the evidence paths declared by the returning reviewer are unchanged. A missing evidence declaration or an unverifiable tree must leave the case open. Run the native and CSV adapters on the same cases. Require every disposition to match the fixture oracle.

## Integration replay registration

Exercise the final format with real `seikika assess check` output from a disposable fixture portal. A current ready result must be accepted by Seikika's assessment schema and freshness check. Verify that altered queue bytes, a different reviewer, and an unavailable revision produce no ready output. Protect the changed-tree comparison against symbolic links and Git entries other than regular files. Replay the common pilot corpus after these changes and keep its outcomes. Confirm a returning case can travel with a read-only control, and that a changed control is surfaced separately.

## Longitudinal fixture registration

Use one executable sample check and one fixed oracle. Compare a minimal check and baseline script with Seikika's normal report and ratchet. Evaluate unchanged debt, remediation, a repeated check after a reviewed improvement, a regression against the improved baseline, a harmless move, an unobserved result, a newly failing subject, an explicitly tightened standard, and a second portal reusing the definition. Both arms must agree with all expected gate decisions. Capture report time, bytes, and exit status. Report the scripted result as a gate preflight. Provider usage, prompt-led behavior, and independent human or agent effort require the scored round.

The second replay adds a report guard. The subject with missing evidence must remain visible as unknown, and each subject's reported outcome must match the thin gate. The first run's omitted subject triggered this guard design.

The next replay drops a whole required observation from the shared probe. A separate expected-subject inventory defines its correct outcome. The report must show that subject as unknown and the gate must block.

## Run the checks

From the repository root, use fresh output directories.

```sh
cargo build --locked -p seikika-cli
python3 experiments/assessment-improvement-ab/preflight.py --output /tmp/assessment-preflight
python3 experiments/assessment-improvement-ab/smoke.py --output /tmp/assessment-smoke \
  --seikika target/debug/seikika
python3 experiments/assessment-improvement-ab/sustain.py replay \
  --output /tmp/assessment-sustain --seikika target/debug/seikika
```

The [results](RESULTS.md) record measured outcomes. The [assessment design](../../docs/design/scorecards-for-scorecards.md#exchange-review-packets) describes the operator workflow.
