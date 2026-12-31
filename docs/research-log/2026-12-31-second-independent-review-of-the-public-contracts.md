---
date: 2026-12-31
---

# Second independent review of the public contracts

The same 15 [public contracts](../design/public-contracts.md) as in the
[first review](2026-12-31-independent-review-of-the-public-contracts.md) were assessed again, by the
same agent (Claude Opus 5.6), after their release checks, behavior lists and the rubric had changed.
The agent wrote neither the catalog nor the rubric nor the checks. The HTTP API, the agent tools, CEL,
entity IDs and package pins are still left out. All trials ran on commit `d59789c80`.

## Result

No contract passes all five criteria. Reserved kinds, portable datasets and the portal database pass three.

| Criterion | Pass | Fail | First review |
| --- | --- | --- | --- |
| The promise is clear | 1 | 14 | 2 passed |
| Visible behavior is listed | 6 | 9 | 0 passed |
| A break would be caught | 2 | 13 | 1 passed |
| Change has a path | 10 | 5 | 7 passed |
| Change is announced | 1 | 14 | new criterion |

The rows are not fully comparable, because the rubric's guidance changed too. Portable datasets lost
the first criterion for that reason: it now asks whether a limit may get lower. Change has a path
rose mostly because the notice became a criterion of its own.

## The breaks of the first review

The first review found breaks that every listed test passed. Eight were made again, and each now
fails a test with a fitting name.

| Break | Test that fails now |
| --- | --- |
| Connector feature `retry` renamed | `a_session_with_the_last_release_goes_the_same_way` |
| Connector field `retry_after` renamed | `every_field_of_the_other_released_schemas_is_still_accepted` |
| Reserved rubric ids built differently | `reserved.reidentified` |
| Baseline key of campaigns renamed | `every_part_of_a_baseline_that_0_21_0_wrote_still_holds` |
| Version of a rubric with revisions computed differently | `an_assessment_of_revised_criteria_that_0_21_0_wrote_is_still_fresh` |
| Command `verify` renamed | `every_command_flag_and_value_of_the_last_release_still_works` |
| Word `off` of `SEIKIKA_SURFACES` renamed | `every_variable_and_word_of_the_last_release_is_still_read` |
| Metric label `outcome` renamed | `each_recorder_writes_its_own_metric_with_its_own_value` |

A renamed mode of the ratchet step now fails
`github_steps_still_take_every_mode_of_0_21_0`.

## New breaks

Each change was made in the code, the listed release checks were run, and the change was reverted.

| Contract | Change | Noticed |
| --- | --- | --- |
| Metrics | Other histogram buckets | yes |
| Metrics | Request time recorded in milliseconds where the server measures it | no |
| Connector protocol | A field that no feature announces, on every command | no |
| Connector protocol | Two deliveries in place of three | no |
| Connector protocol | Largest frame 1 MiB in place of 8 | no |
| Deployment settings | Word `openfga` of `SEIKIKA_AUTHZ_CHECKS` renamed | no |
| GitHub steps | The report step no longer fails the job | no |
| GitHub steps | Output `result` in capitals | no |
| Command line | `validate` exits 3 in place of 1 | no |
| Command line | `ok` renamed in the JSON of `validate` | no |
| Ratchet baseline | Key `unknown` renamed | no |
| Assessment files | Quotes compared with their line breaks | no |
| Portable datasets | 1 MiB of data in place of 128 | no |

Four patterns explain them:

- **Names are compared and meanings are not.** A default, a unit or an exit status keeps its name.
- **The number is passed in by the test.** The metric tests call the recorder themselves, so a wrong
  number from the server never reaches them.
- **The comparison allows more than was recorded.** That is right for optional parts and hides a
  field that should have been negotiated.
- **The list is taken from the documentation.** A word that no page writes as `NAME=word` is not in
  the released list.

The change to quotes was also tried on a real file. A valid assessment with a quote over two lines
was refused, and `assess check` exited 1. For the key `unknown` only the changed report was seen. No
effect on an old baseline was shown.

## Trials

- `scripts/backstage-acceptance.sh` passed with this build and 19 entities.
- A portal with 252 entities served as Backstage gave 200 for `by-query` without a limit and 252 for
  `entities`. The page size is not documented.
- The dataset matrix with the published 0.13.0 and 0.14.0 passed in both directions.
- `seikika validate --format json` exists, so the behavior `cli-text-output` is wrong about it.
- The code of the other surfaces is the same as in the first review, so its trials were not repeated.

## Not tried

- `scripts/image-rollback-acceptance.sh` needs Docker. It was read. It stores and
  reads one component, and no run, token or notification.
- No page component was drawn, no chart was installed, and no step ran on GitHub.
- The chart's values were not changed. No listed release check reads the chart.

## The rubric

- The five changes make `promise-is-clear` much easier to judge. They also explain nearly all of its
  failures: the rules exist in proposals, and the pages that dependents read don't state them.
- `break-would-be-caught` needs a stopping rule. Someone who goes on breaking things finds a gap in
  any finite test. This review failed a contract when an ordinary user would notice the break, and
  passed it with a remark when only an unusual file would. The guidance should say so or say otherwise.
- `change-is-announced` can be met by one sentence for all contracts, on where a notice appears and
  for how many releases both ways work. One such rule would settle most of the 14 failures.

## Rule expressions, the HTTP API and the agent tools

Their changes landed after the 15 reviews above, so they were assessed next, on commit `bd27e1b6a`.
None passes all five criteria. Rule expressions pass two, listed behavior and a path for change. The
other two pass none. Entity IDs and package pins are still left out.

Breaks were made one at a time. The listed release check is `contract.rs` of each crate.

| Contract | Change | Release check | Other tests |
| --- | --- | --- | --- |
| Agent tools | An argument of `graph` renamed | caught | not caught |
| Agent tools | No structured result | missed | `mcp.rs` |
| Agent tools | Failed calls without `isError` | missed | `mcp.rs` |
| Agent tools | No hints such as `readOnlyHint` | missed | `mcp.rs` |
| Agent tools | `query` returns 50 entities in place of 200 | missed | missed |
| HTTP API | No `x-seikika-audience` | missed | `api_behaviors.rs` |
| HTTP API | No `x-seikika-snapshot` | missed | `api.rs`, `authz.rs` |
| HTTP API | Another code for a missing entity | missed | `authz.rs` |
| HTTP API | No `fix` in scorecard results | missed | `authz.rs`, `mcp.rs` |
| HTTP API | A history covers 30 days in place of 90 | missed | missed |
| Rule expressions | `startsWith` answers as `endsWith` | missed | `conformance.rs` |

"Missed" by other tests means the test files that the contract lists. The whole suite was not run for
each break. The pattern differs from the first 15: here the tests are good, and the wrong ones are
named as the release check. The API's check compares two files and asks no portal.

Trials:

- The command line of 0.21.0 read a portal of this build. Seven reads gave the same output as the new
  command line.
- A reader without access to the details of a scorecard gets `rules` with `redacted`, `requires` and
  `visible_to`, which a script can take for three rules. No behavior entry has that.
- 0.21.0 and this build refused the same unknown functions. Three checks that can never work were
  accepted by 0.21.0 and get a `cel.type` warning now.

No official MCP client was run, and no client was generated from the OpenAPI file.

Three earlier reviews became outdated when the effort branch was merged: access models, the manifest
and surface programs. The changed paragraphs, on what a read token may do and on `ui.bundles`, were
read again. They touch no verdict, so only the hashes changed.
