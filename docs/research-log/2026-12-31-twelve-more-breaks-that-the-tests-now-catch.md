---
date: 2026-12-31
---

# Twelve more breaks that the tests now catch

The [fourth review](2026-12-31-fourth-independent-review-of-the-public-contracts.md) made breaking changes that passed every test that the
[public contracts](../design/public-contracts.md) list as a release check. We added tests and made each
change again, one at a time.

| Change | Test that fails now |
| --- | --- |
| An hour in `freshness` counts as a minute | `lags_and_ages_are_in_seconds` |
| `seikika_snapshot_lag_seconds` in milliseconds | `lags_and_ages_are_in_seconds` |
| `seikika_snapshot_age_seconds` in milliseconds | `lags_and_ages_are_in_seconds` |
| `seikika_recompute_seconds` in milliseconds | `lags_and_ages_are_in_seconds` |
| `-o json` of a read prints the entity one level deeper | `reads_of_a_portal_answer_as_in_the_last_release` |
| `SEIKIKA_STATE_DIR` ignored | `connectors_and_surfaces_stay_off_and_the_state_stays_in_its_directory` |
| `SEIKIKA_SESSION_TTL` gives 12 hours in place of the two days it says | `browser_sign_in_is_configured_whole_or_not_at_all` |
| The report step ignores `working-directory` | `github_steps_pass_their_inputs_on_as_0_21_0_did` |
| The output `verdict` is missing | `github_steps_fail_the_job_and_name_the_result_as_0_21_0_did` |
| The output `baseline` is missing | `github_steps_fail_the_job_and_name_the_result_as_0_21_0_did` |
| The output `html` is missing | `github_steps_fail_the_job_and_name_the_result_as_0_21_0_did` |
| A complete read removes nothing | `a_complete_read_removes_what_it_left_out` |

The published 0.21.0 served its own reference portal and printed what seven commands read from it. This
checkout prints the same.

## What still gets past the tests

- `SEIKIKA_TOKEN_MAX_TTL` is new since 0.21.0. A unit test of the server covers it, and no release check does.
- The recompute time is only compared with the time that the whole test took.
- Two functions read a time such as `15m`. The test above covers the one that connectors use.

The rubric still doesn't say how to judge a preview. We leave that open until the
[rule on notice](../design/notice-of-change.md) is decided, because changing the rubric outdates every review.
