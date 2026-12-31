# How saved results, assessments and commands may change

*Status:* Proposal. The tests against 0.20.0 and 0.21.0 are built. The rules below are open.

Repositories keep two files that Seikika writes or checks: the scorecard baseline (`results.json`) and
assessments. Their CI jobs name our commands. A release can't update any of them. This page proposes
what may change, for operators and for maintainers of Seikika. It is about the box: what it remembers.

## What we checked

The published 0.20.0 program and this checkout ran on the same small portals.

| Question | Finding | Test |
|---|---|---|
| Does a baseline from 0.20.0 still match? | Yes, byte for byte when written again, finding keys included | `a_baseline_that_0_20_0_wrote_still_holds` |
| Is an assessment from 0.20.0 still current? | Yes. The rubric, scorecard, rule, kind, field, connector and portal versions are the same | `an_assessment_that_0_20_0_wrote_is_still_fresh` |
| Does a baseline from 0.21.0 with measures, finding keys, waivers and campaigns still match? | Yes, and an update keeps the day each campaign began | `every_part_of_a_baseline_that_0_21_0_wrote_still_holds` |
| Is a review of criteria with revisions from 0.21.0 still current? | Yes | `an_assessment_of_revised_criteria_that_0_21_0_wrote_is_still_fresh` |
| Do all commands still work? | All 71 commands of 0.21.0 do, with their flags, defaults and listed values | `every_command_flag_and_value_of_the_last_release_still_works` |
| Can a script tell "no" from "couldn't run"? | Yes for the commands tried: 1 and 2 | `exit_status_tells_a_failed_check_from_a_command_that_could_not_run` |

These are trials on small portals. They don't cover every kind of rule or rubric.

## Proposed rules

1. **Each file names its format.** `seikika-report/v1` and `seikika.com/assessment/v1` stay readable for
   all of 1.x. A new major format gets a new name, and the release that introduces it reads both.
2. **Baselines may gain parts.** Older releases ignore a part they don't know.
3. **Assessments stay strict.** A misspelled field in a judgment must not pass unnoticed. A new optional
   field needs the newer release wherever the file is checked, and the release note says so.
4. **Versions stay comparable.** An assessment is current while the version it stores matches. A change
   in how a version is computed makes every review outdated at once. It waits for a new major format,
   or the release accepts the old calculation too.
5. **Commands:** a command or flag goes only in a major release, after a minor one that warns. Exit
   status 0, 1 and 2 keep their meaning. JSON output only gains fields. Text for people may change.

## Faults to fix before 1.0

**A renamed level loosens the gate.** If a baseline holds the level `platinum` and the scorecard no
longer has it, a subject that is now at `bronze` counts as changed and not as a regression. Proposal:
refuse the baseline and name the scorecard and level. `--update` stays the way to accept the rename.

**Nothing says that text output may change.** `seikika validate --format json` exists, and tools can still
parse the text. Proposal: say that the text may change where a command also offers JSON.

## Sources

- Trials on 2026-12-31 with the 0.20.0 release archive for Linux, checksum verified
- [Public contracts](./public-contracts.md) and [what the manifest promises](./manifest-contract.md)
- [Ratchets](../../npm/site/src/content/docs/operators/ratchets.mdx) and
  [assessments](../../npm/site/src/content/docs/operators/assessments.md)
