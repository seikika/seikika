---
date: 2026-12-31
---

# Released snapshots catch the breaks that the review made

The [independent review](2026-12-31-independent-review-of-the-public-contracts.md) broke nine contracts on
purpose, and only one listed release check noticed. The release checks now hold what 0.21.0 accepted and named,
`scripts/version-packages.sh` renews them, and the same breaks were made again.

| Break | Test that fails now |
|---|---|
| Connector feature `retry` renamed in the hub | `a_session_with_the_last_release_goes_the_same_way` |
| Field `retry_after` renamed in the schema | `every_field_of_the_other_released_schemas_is_still_accepted` |
| IDs of rubrics start with another word | The tests of `reserved/contract.rs`, with `reserved.reidentified` |
| Key that stores campaign starts renamed | `every_part_of_a_baseline_that_0_21_0_wrote_still_holds` |
| Hash of rubrics with revisions | `an_assessment_of_revised_criteria_that_0_21_0_wrote_is_still_fresh` |
| Command `verify` renamed | `every_command_flag_and_value_of_the_last_release_still_works` |
| `SEIKIKA_SURFACES=off` becomes `none` | `every_variable_and_word_of_the_last_release_is_still_read` |
| Metric label `outcome` renamed, with the expected lines beside it | `each_recorder_writes_its_own_metric_with_its_own_value` |
| Ratchet `mode: check` renamed | `github_steps_still_take_every_mode_of_0_21_0` |

The ninth, the format name of portable datasets, failed before and was not repeated.

## How the snapshots were made

- The list of commands comes from the published 0.21.0 archive for Linux, checksum verified. So do the baseline
  and the hash of the assessment. In the baseline the day that each campaign began was then set back by hand,
  because a lost start is written again with today's date and would look right on the first day.
- Schemas, portals, settings, steps and metrics come from the tag `v0.21.0`.
- The connector session was recorded with this checkout. Its `seikika-connect-core` is the same as that of the tag.

## What they don't show

- Settings and their words are found by searching the code, so a changed meaning goes unnoticed.
- The JSON that commands print has no comparison, and neither do the chart's values.
- The session has one connector and 19 steps. It holds each message that a connector can send, not each field.
- The breaks are the ones the review published. Others can still get through.

The longer lists of visible behavior lower some scores, such as the connector protocol from gold to bronze. Nothing
got worse there: the list was too short before.
