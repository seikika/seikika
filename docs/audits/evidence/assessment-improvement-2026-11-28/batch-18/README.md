# Meets campaign batch 18

The [20 subjects](cohort.txt) cover sixteen repairs to original crate, scorecard and stage assessments and four evidence requests. The clean opening snapshot was 284 of 375 passing. One timed collection returned all 20 review briefs and 16 original briefs in 19.484 seconds.

## Assessment and repair

An API regression verified that a resync holds deletes at the 90% threshold and applies a smaller deletion. The v0.2.1 tag run proved that the image job has shipped, so the release stage no longer advertises the historical gap or embeds an old tag in its command list. Both source changes were re-briefed before updating their assessments. Sixteen originals were updated against current evidence. The first report retained 284 passes. Four existing evidence requests retain their unresolved judgments. [Reproductions](reproductions.md)

## Retrospective

The re-brief for the two changed subjects returned their live versions. To tell what drifted from the stored originals, the operator still had to open the original YAML files and compare those recorded hashes with the current brief. That is the same comparison the CLI already performs for the queue's own assessment. Include the original's stored state and hashes in each primary brief, then verify them against the independent file read and repeat the frozen cohort.

## Framework change and replay

The original brief now includes its recorded assessment state and hashes. The live fast-feedback probe reported a stale original, and the stored hash matched an independent read of the actual assessment file. An integration fixture checked both fresh and stale originals at a moved path. The frozen cohort's 53,819-byte queue matched exactly before and after this change.

The batch retained all **284 of 375** verified passes. Its sixteen repaired originals now await independent review. The [cohort outcomes](outcomes.csv) record those handoffs and the four unresolved evidence requests. The ratchet, 15 API unit tests, 48 CLI unit tests, 12 CLI integration tests, 173 self-portal assertions and Clippy passed. Live campaign verification skipped the runner and GitHub Actions connectors.
