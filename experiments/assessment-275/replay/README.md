# What the historical outputs establish

The published ZIP has SHA-256 `16a77e23d6f4bef05c3c107892e13e1697131545bfbbcb533fbe5e403934b8c3`. The replay verifies every member against its manifest and all 87 raw outputs against their individual size and checksum. The finished table contains 17 briefs with 12 distinct subject/contract pairs under a single rubric. Action admission has five pairs, deployment three, shared publication three and connector isolation one. Eleven briefs say stale, four missing and two fresh. Every brief has an empty `reviewGaps` list. The table preserves each sample, including repeated fingerprints. A matching commit column means the same subject hash was saved at that revision. The command revision, duration and reviewer effort for each historical brief are unknown. See [issue and evidence archive](https://github.com/seikika/seikika/issues/275).

| Historical case | Observed input, decision, and outcome | Supporting records within the ZIP |
| --- | --- | --- |
| Shared test file | All eight committed contract stamps across the two security commits recompute exactly from their declarations and file contents. Holding all other final inputs fixed and substituting just the preceding test blob takes deployment from `374e923320b3` back to the saved earlier `2259fb81e6b3`. The hash operation contains no line- or criterion-level attribution. Which deployment judgment merited rereading requires an independent decision. | `raw/264-frozen-deployment-defaults.json`, `raw/264-posterr-deployment-defaults.json`, both sets of declarations and receipts under `revisions/` |
| Citation edit | The deployment draft's meaningful-oracles reason and the committed reason are identical after replacing “The smoke” with the executable path. The draft baseline identifies that criterion as missing a citation. Naming the script made the assertion findable. The archived final scoped check records four fresh passes. There is no isolated timed run for this wording change. | `raw/257-deployment-defaults-review.txt`, `raw/257-baseline-frozen`, `revisions/b4dd7aeb/product-security-deployment-defaults.yaml`, `raw/264-posterr-validated.json` |
| Substantive behavior | The error-return assertion observed 404 and expected 503 against the previous behavior. The same named test passed in the rebuilt ten-test authorization suite. The new check distinguished outcomes an earlier review had missed. This is a positive control for detecting substantive review value. | `raw/264-preview-red.log`, `raw/264-preview-green.log`, `raw/264-preview-final-authz-rebuilt.log` |
| Concurrent verdict edits | Git reported content conflicts in the deployment and connector-isolation verdict files. The results file and lockfile auto-merged. The four source revisions preserve the work to compare. The record counts conflicted files; it supplies no effort estimate or proof that either concurrent judgment was redundant. | `raw/264-merge`, `raw/264-merge2`, `revisions/` |

At the captured mid-run state, all four maintainer-security scorecard checks passed. On the testing-review scorecard both action and deployment showed meaningful-oracles gaps, connector isolation was stale, and shared publication was silver. `midrun-live-scores.extract.json` records this observation. A later ratchet with three entities short still reported no regressions. The final ratchet recorded zero short while explicitly excluding 134 unknown outcomes. These are distinct measurements. Read `raw/264-ratchet2` and `raw/264-final-ratchet` alongside the scoped assessment results.

## Reproduce

Use a full repository checkout, Python 3, PyYAML and a local copy of the pinned ZIP. The script reads Git objects and never runs historical server code. Its controlled substitution reconstructs intermediate Git blob `eff249398333e3faeb7bc124ec6a708142233819` from two publicly committed versions and checks the resulting object ID. Thus the replay also works in a checkout without the original session's unreachable blob.

```sh
curl -fLsS -o /tmp/assessment-275.zip \
  https://raw.githubusercontent.com/seikika/seikika/edebe7a8856bd1bb73374f603b3f4a5fad892640/assessment-retrospective-2026-12-01.zip
python3 experiments/assessment-275/replay/replay.py /tmp/assessment-275.zip > /tmp/assessment-275-briefs.csv
diff -u experiments/assessment-275/replay/briefs.csv /tmp/assessment-275-briefs.csv
```

Checksum, brief inventory, hash recomputation and case checks fail before the CSV is printed. A blank commit match in the table means neither of the two checked security-branch snapshots carries that fingerprint. The raw archive also indexes empty sidecars. There is no complete session transcript or prospectively measured historical timing.
