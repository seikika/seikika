# How settings, metrics and GitHub steps may change

*Status:* Proposal. The tests against the last release are built. The rules below are open.

Deployment files, dashboards, alert rules and workflows name our variables, metrics and step inputs. A
release can't update any of them, and most fail silently: an alert on a renamed metric just never fires.
This page proposes what may change, for operators and maintainers. It is about the box: how it runs and
reports.

## What we checked

| Question | Finding | Test |
|---|---|---|
| Are the variables that 0.21.0 documents still read, with their documented words? | Yes, all 65 | `every_variable_and_word_of_the_last_release_is_still_read` |
| Did a metric change its type, unit or labels? | No, none of 23 | `every_metric_of_the_last_release_keeps_its_type_unit_and_labels` |
| Did a GitHub step lose an input or output, or change a default? | No, in all five steps | `github_steps_keep_the_inputs_defaults_and_outputs_of_the_last_release` |
| Do the ratchet and report steps take every `mode`? | Yes | `github_steps_still_take_every_mode_of_0_21_0` |
| Do they fail the job, and name the result with the same word? | Yes | `github_steps_fail_the_job_and_name_the_result_as_0_21_0_did` |
| Does the chart keep its values and defaults? | Yes, nothing changed yet | `the_chart_keeps_its_defaults` |

The comparison with 0.20.0 found nothing gone either. The first test searches the code for the name and, in the
same file, for the word. It can't tell whether a value still means the same, and it leaves out words that the
code spells another way. We also started the 0.20.0 program with wrong settings, which gave the faults below.

The Helm chart was first published with 0.21.0. Its `values.schema.json` refuses unknown keys, so that
release sets the names that later ones have to keep.

## Proposed rules

1. **A documented name stays.** A variable, chart value, metric or step input goes only in a major
   release, after a minor one that logs a warning. The new name works beside the old one until then.
2. **An undocumented name is internal.** The deployment page says so and lists the supported ones.
3. **A default that decides access or a gate never gets looser** within a major version.
4. **Metrics may gain labels only with a new metric.** An added label splits a series, so an alert that
   sums nothing counts differently.
5. **Steps may gain optional inputs.** A new required input is a break.

Rule 4 is stricter than the [metric catalog](../../crates/seikika-telemetry/METRIC_CATALOG.md), which calls an
added label a minor change.

## Faults to fix before 1.0

| Fault | Proposal |
|---|---|
| A misspelled `SEIKIKA_` variable is ignored. `SEIKIKA_CONNECTOR=off` starts every connector | Warn at the start and name it |
| Switches take different words. `SEIKIKA_ALLOW_UNRESTRICTED=true` has no effect, and only `1` has | One set of words for every switch |
| Two metrics are never recorded, so an alert on them can't fire | Remove `seikika_command_duration_seconds` and `seikika_scoring_backlog` |

## Sources

- Trials on 2026-12-31 with the 0.20.0 release archive for Linux, checksum verified
- [Public contracts](./public-contracts.md) and [observability](./observability.md)
- [Deploy and operate a portal](../../npm/site/src/content/docs/operators/deploy.md)
