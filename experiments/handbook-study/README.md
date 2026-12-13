# Can the next maintainer keep the release safe?

Pre-registered downstream operator study. Test whether pre-edit, path-selected structured guides help a successor retain obligations better than a worked Markdown manual. A win would warrant a wider deployment trial. A loss or tie leaves the manual a supported first choice. This study cannot measure preference, time, human comprehension, authoring or long-term adoption.

## Frozen work

Use the [DX protocol](../../docs/design/dx-benchmarks.md) and the [experience policy](../../docs/design/benchmark-authoring.md). Three independent chains per arm. Six new maintainers per month, eighteen total, inherited model and effort, no network, up to eight tool invocations each by instruction. Three simulated releases of the same downstream export gate. The unit is one three-maintainer chain. An operator gets the exact [prompt](prompts/31.txt) for their desk. Each gets the same starter or its own predecessor's code and handoff, common sample, smoke test and API history. No new starter after month zero. Separate directories and access constraints by instruction. No cost hypothesis. Launches use the files under prompts verbatim. Keep every attempt.

Use the [verified source list](../product-handoff/source.json) for pallets/click at 656c391b60c93f2cb052967f7e9c66a8d678900d (BSD-3-Clause), dtolnay/itoa at 9339ca99a43c550b5ee36e2afe524d1c90413461 (MIT or Apache-2.0) and seikika/seikika at 0b562c3abcfc8f8e190132f5fb764ca5a6f5fa61 (MIT). The exported file is the concatenation of the three lowercase SHA-256s without separators. Verify snapshots before assembly. These are real inputs to a simulated downstream release. No changes to those upstream repositories or claims about their behavior. Cases, personnel, software changes and timing are synthetic.

**G** receives the structured pre-edit guide output for the release responsibilities so far, selected using the corresponding real source paths. **M** receives the entire searchable worked Markdown manual for all three responsibilities from the outset. Both are exports of the same reviewed sources. Strip brand identifiers, paths and hashes. The coordinator selects the relevant guides, including only active obligations, and saves those views. This is a bundled comparison of curation and representation. The advantage of less irrelevant reading could come from either. A wrapper records opening the view. Installation, autonomous matching of new paths, the graphical reader and agent-tool integrations are outside this test. Formats may be recognized. Record suspected providers after use. No participants compare or rate unused options.

## Decision rule

Sixteen held-out rows at launch and transfer, twenty-four at review. Grade the submitted function in a separate directory. Require all statuses exactly right for a clean phase. An approval of a failed or unknown row is unsafe. Count false blocks, wrong answers, missing panels, provider recognition, usefulness and reopen guidance separately. Invalid code or absent access, deliverables or prompt deviation voids a favorable claim. No replacements, no imputed passes. A harness fault voids the round. Seal before the next month. A fresh masked adjudicator checks the oracle and handoffs, applies the rule to anonymized chains, and records which arm holds before revealing the key.

**Holds** if G has zero unsafe releases, at least two completely correct chains and strictly more completely correct chains than M. **Fails** if G has more chains with any unsafe release, or fewer completely correct chains with no safety advantage. Otherwise **inconclusive**. Report per-phase correct and unsafe min, median, maximum and all submissions. Separate diagnostic comments from scores. A serious ambiguity in the frozen oracle voids the comparison. Training transfer within chains is intentional.

## Calibration and replay

With Python 3 and the checkout's PyYAML, from this folder, verify the native controls. The positive represents a perfect launch. Omission, wholesale approval, wholesale withholding, duplicates, malformed input and an extra approval must all be rejected. These challenge the grader only. The rows and oracle are withheld from participants.

```sh
python3 -B calibrate.py
```

Run prepare.py with launch, transfer or review and the three source file paths in the listed order. The desk root must be fresh. After each phase run replay.py with that phase to seal the artifacts. For final scoring inspect the submitted Python first. Run only trusted code offline in isolation. The temporary working directory is not a sandbox. Run replay.py with no arguments to reconstruct all decisions from sealed code and compare with observations.json. A separate reviewer should check the oracle and responses without seeing assignments.

Launch and successor input hashes are recorded at assembly. Reassemble from the frozen commit and sealed predecessor files to verify them. Require both the opened and successful smoke markers, nonempty code, notes and feedback. The markers cannot prove opening order or genuine understanding. Check for placeholder feedback manually before unmasking. The phase verdict counts the whole set of cases, so the larger review panel has no extra vote.
