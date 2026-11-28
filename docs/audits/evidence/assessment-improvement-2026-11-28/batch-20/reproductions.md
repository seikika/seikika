# Batch 20 evidence reproductions

The fixture probes started from local revision `c975763a` and used the repository's fixture portal and package definitions. The batch archive holds both JSON reports, the modified NDJSON and the script that builds it. The rule verdicts below describe those probes.

## CLI skill coverage

In a copy of the fixture portal, `seikika report --fixtures -o json` gave `command:validate` a pass and `command:push` a fail on `cli-skill/has-skill`. A copied workspace document record with path `plugins/seikika-operator/skills/workflow-overview/SKILL.md` and `captures.commands: [push]` changed `command:push` to pass. The validate control stayed passing. This isolates the scorer's treatment of an incidental mention. The inputs to the scorer do not carry skill ownership, flag instructions or exit-code guidance.

## Fix location

The fixture report evaluated six synthetic rule records through the same scorecard as production. Each record checked the `status` field.

| Fix text | Evidence | Verdict |
| --- | --- | --- |
| Wait for another report. | none | fail |
| Retry this pass/fail check. | none | pass |
| Retry this check ` after review. | none | pass |
| Restart the statusboard later. | none | pass |
| Wait for another report. | reads `entity.title` | pass |
| Update settings/config.yaml. | none | pass |

The three text checks and the evidence check therefore need separate controls when tightening the location heuristic. Keep a valid path as a positive control.

## Offline CI lint

Pinned zizmor 1.32.0 scanned the existing `.github/workflows/release.yml` in SARIF mode. The two offline runs used the same workflow and removed GitHub token variables. The second run included diagnostics covered by lint exceptions.

| Mode | High | Medium | Low | Informational |
| --- | ---: | ---: | ---: | ---: |
| Default exceptions | 3 | 3 | 2 | 4 |
| Include exceptions | 3 | 3 | 3 | 4 |

The current probe establishes a low-severity difference and three high diagnostics under both modes. The historical scratch workflow and its high-severity differential remain unverified. The archived tool output and workflow digest pin this observation.

## Rubric discrimination

The fixture report for `rubric:seikika/rule-quality` reached silver. `discriminates` failed and named `fix-leads-to-pass` as needing a passing and a failing example. The current fix instructs the author to assess representative examples in those categories. This observation provides a named fixture for the gold boundary. The older assessor's exact 19-assessment input set remains unverified.
