# Meets campaign batch 01

Maintainer SDLC. This batch tested the merged [assessment queue](https://github.com/seikika/seikika/pull/185) on 20 pending reviews of agent instruction, skill and CLI standards. The [cohort](cohort.txt) was frozen by entity ID before collecting the baseline at `b9a38a0f`. The [outcomes](outcomes.csv) include the next action for each remaining item.

## Assessment and repair

The collected baseline had **20 pending** cohort items and **92 of 375** passing in the campaign. One collector run took 20.2 seconds and emitted 163,919 bytes including briefs for all 20 items. Each original assessment was checked against current sources and the pre-change implementation where its claims described historical behavior.

- Agent instruction checks now require a command in code, use the shared document link checker, find a resolving decision-log link, and count hidden Markdown comments.
- Skill checks now measure an actual ordered list, require a nonempty fenced example, and count distinct nonblank eval prompts. The shared comment detector distinguishes visible code examples from hidden reference notes.
- The recorded three-step threshold is a local policy choice. Extractor unit tests exercise the old edge cases, and the 170 portal checks passed.

The cohort reached **10 of 20** passing. The campaign reached **102 of 375**, with its previous 92 passes retained. Ten current reviews still identify unsupported claims, insufficient evidence, or incomplete repair guidance. A behavior repair and a trustworthy assessment of that behavior are separate outcomes. The campaign check had no invalid files, and the ratchet reported no regressions. Both runs skipped the runner and GitHub Actions connectors.

## Retrospective

A single batch snapshot supplied every brief and preserved the same review subjects on rerun. The provenance record made the clean baseline and the selected connector exclusions explicit. The queue exposed which remaining items need repair or additional evidence after a current review. Fixing a rule did not erase factual errors in the historical assessment.

The selected IDs were already stored in a file, but each run needed a shell loop to turn them into 40 arguments. The rerun had to reproduce that shell logic exactly. Accepting a cohort file directly should remove the wrapper and make the same set easier to review and replay. A file with no usable IDs must fail before connector collection, since it would otherwise silently broaden the batch. Verify the file selector against the explicit arguments on this exact cohort.

## Framework change and replay

The CLI now accepts `--entity-file` and rejects empty files before collection. The replay replaced 40 ID arguments and the wrapper with one file option. Its 84,402-byte JSON output matched the explicit-argument run byte for byte, and the run manifest retained the same 20 subject IDs and a verified output digest. The cohort remained at 10 passing and 10 pending, with six repair items and four evidence-collection items.

```sh
seikika assess check .seikika --skip runner,github-actions --queue \
  --campaign review-assessment-evidence --rubric assessment-quality \
  --entity-file docs/audits/evidence/assessment-improvement-2026-11-28/batch-01/cohort.txt \
  --with-briefs --limit 20 -o json
```
