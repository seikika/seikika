# Meets campaign batch 20

The cohort covered the four remaining evidence requests and used 16 existing handoffs as controls. The campaign retained **284 of 375 verified passes**. All 91 outstanding assessments now await independent review. [Frozen cohort](cohort.txt) · [Per-subject outcomes](outcomes.csv)

## Assessment and repair

Four original judgments were updated against pinned evidence. The CLI skill coverage and fix-location fixtures expose specific false positives. The rubric fixture reports which criterion lacks a passing and a failing example. A current, pinned workflow lint replay found three high findings in both modes. That provides a reproducible current example and leaves the historical high-severity differential uncertain. The historic rubric aggregate remains unverified, and the updated assessment cites the named fixture for its boundary claim. The original assessors retain attribution and Codex is credited for the revisions. [Reproductions](reproductions.md)

## Retrospective and framework change

The opening queue returned the four review briefs but omitted every original brief, even with `--with-primary-briefs`. The review tasks required locating the originals and checking their current hashes before collecting evidence. One separate original brief cost 18.304 seconds in addition to the 19.629-second queue collection.

`--with-primary-briefs` now includes originals for evidence requests. One 19.085-second collection returned all four original briefs and the same 20 cohort rows. The output grew from 53,559 to 68,427 bytes. One shared rubric entry and the rest of the combined sample matched the independently retrieved original brief, with the combined result also carrying the stored hashes. This comparison measures one repeat of the collection and one standalone original brief. It leaves operator read time and token use unmeasured. [Campaign procedure](../../../../design/scorecards-for-scorecards.md#work-through-a-campaign)

## Replay

Replaying the repaired cohort produced byte-identical outputs, preserved the 16 controls and transferred the four revised originals to independent review. The full gate showed 91 below Meets, with no invalid inputs and no unmatched subjects. The assignment export matched every outstanding row to its original file, current hashes and declared participants. The full passing ID set matched batch 19. Live campaign verification skipped the runner and GitHub Actions connectors.

The documentation ratchet caught the link to the outcome CSV before the campaign replay generated that file. The final sequence produced and staged the artifacts before updating the baseline and running the strict ratchet. The ratchet, 48 CLI unit tests, 12 assessment CLI integration tests, 173 portal assertions, Clippy, and the Agent Skills reference validation passed.
