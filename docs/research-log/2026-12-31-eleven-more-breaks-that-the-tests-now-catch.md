---
date: 2026-12-31
---

# Eleven more breaks that the tests now catch

The [last review](2026-12-31-third-independent-review-of-the-public-contracts.md) again made breaking changes on purpose, and some passed
every test that the [public contracts](../design/public-contracts.md) list as a release check. We added
tests, some for neighbours of those changes, and made each change one at a time.

| Change | Test that fails now |
| --- | --- |
| Nine commands at once for a connector that offers one | `a_connector_gets_no_more_commands_at_once_than_it_offers` |
| A refused `get`, `query` or `score` exits with 0 | `a_read_that_the_portal_refuses_does_not_exit_with_0` |
| `SEIKIKA_CONNECTORS=off` ignored | `connectors_and_surfaces_stay_off_and_the_state_stays_in_its_directory` |
| `SEIKIKA_SURFACES=off` ignored | `connectors_and_surfaces_stay_off_and_the_state_stays_in_its_directory` |
| Lag of a connector in milliseconds | `lags_and_ages_are_in_seconds` |
| Mode `ci` no longer passes `--ci` | `github_steps_pass_their_inputs_on_as_0_21_0_did` |
| The report script ignores `skip` | `github_steps_pass_their_inputs_on_as_0_21_0_did` |
| The ratchet step no longer hands `skip` to the script | `github_steps_pass_their_inputs_on_as_0_21_0_did` |
| `search` gives 10 entities in place of 20 | `an_agent_gets_200_entities_of_a_query_and_20_of_a_search_unless_asked` |
| `by-query` gives 20 entities in place of 200 | `a_page_of_a_query_has_200_entities_unless_asked` |
| A surface has 5 seconds to start in place of 15 | `a_surface_has_at_least_15_seconds_to_say_where_it_listens` |

## What still gets past the tests

- The test of the 15 seconds reads the constant. It doesn't start a slow surface.
- The refused reads come from a pretended portal, so they show what the command does with an answer and
  not when a portal refuses.
- Other switches and settings than these two are compared by name and by the words they take, not by what
  they do.
