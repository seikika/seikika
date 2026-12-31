---
date: 2026-12-31
---

# Fourteen more breaks that the tests now catch

The [second review](2026-12-31-second-independent-review-of-the-public-contracts.md) made breaking
changes on purpose, and 12 passed every test that the [public contracts](../design/public-contracts.md)
list as a release check. Two more, a shorter `query` and a shorter history, passed all tests that the API
contracts list. We added tests and made each change again, one at a time.

| Change | Test that fails now |
| --- | --- |
| Request time recorded in milliseconds | `the_time_of_a_request_is_recorded_in_seconds` |
| A field on every command that nobody negotiated | `a_session_with_the_last_release_goes_the_same_way` |
| Two deliveries in place of three | `a_session_with_the_last_release_goes_the_same_way` |
| Largest message 1 MiB in place of 8 | `a_message_of_8_mib_still_fits` |
| Word `openfga` renamed | `every_way_to_check_permissions_of_0_21_0_is_still_the_same` |
| The report step no longer fails the job | `github_steps_fail_the_job_and_name_the_result_as_0_21_0_did` |
| Output `result` in capitals | `github_steps_fail_the_job_and_name_the_result_as_0_21_0_did` |
| `validate` exits 3 in place of 1 | `commands_exit_and_answer_as_in_the_last_release` |
| `ok` renamed in the JSON of `validate` | `commands_exit_and_answer_as_in_the_last_release` |
| `unknown` renamed in the results | `commands_exit_and_answer_as_in_the_last_release` |
| Quotes compared with their line breaks | `a_quote_that_breaks_its_lines_elsewhere_still_holds` |
| 1 MiB of dataset in place of 128 | `version_1_keeps_its_limits` |
| `query` gives 50 entities in place of 200 | `an_agent_gets_200_entities_of_a_query_and_20_of_a_search_unless_asked` |
| A history covers 30 days in place of 90 | `a_history_covers_90_days_unless_asked` |

A changed default in the Helm chart, which the review did not try, fails `the_chart_keeps_its_defaults`.

## What 0.21.0 left behind

The published 0.21.0 program wrote the answers of 14 command runs and the catalog, scores and permissions
of its own reference portal. This checkout gives the same ones.

## The release job could not have run these

`scripts/version-packages.sh` runs on a machine without the built pages, and two of its programs embed
them. The step that renews the API contract would have stopped the next release there. The script now puts
empty pages in place. We ran that part of it on a copy of the tracked files without any build output, and
it wrote every snapshot. The whole job has not run on GitHub.

## What still gets past the tests

- The reference portal covers the meaning of the parts it uses, and no other part of the manifest.
- Five commands have their JSON compared.
- `a_history_covers_90_days_unless_asked` reads the constant. It doesn't ask a portal, which would need
  Postgres.
- The steps run with a pretended program, so nothing here shows how GitHub itself reads `action.yml`.
