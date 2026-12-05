---
"seikika": minor
"seikika-operator": minor
"meta-scoring": minor
---

Assessments can be checked and rubrics can change without discarding them.

- **Quotes.** A verdict can quote the text it rests on (`quotes: [{path, line, text}]`), and `seikika assess check` refuses a current assessment whose quoted text isn't in the file it names. `assess refresh` refuses to re-pin one whose quotes are gone. A rubric's `requireQuotes: true` makes a quote mandatory. The reserved Assessment kind gains `unquoted` and `unverifiedQuotes`, and meta-scoring's `meta-assessment` gains `quotes-hold` at bronze.
- **Criterion revisions.** Give every criterion of a rubric a `revision` and its verdicts record the revision they answered. Rewording keeps them, a higher revision makes only that criterion due, and a renamed criterion lists its old names in `replaces`. Adding `revision: 1` to an existing rubric makes nothing due. The reserved Assessment kind gains `dueCriteria`, and `rubricCurrent` now means no criterion is due. `seikika validate` reports `rubric.revision` for a rubric with revisions on some criteria only, and `rubric.replaces` for an old name that is still a criterion or is claimed twice.
- **`seikika assess impact`** lists what a rubric edit does to its assessments: each criterion added, removed, renamed, revised or reworded, and how many assessments become due, against `--base <dir>` or the merge base of `--changed-since <ref>`. A new `assess-impact` skill says how to act on rewordings.
- **Findings.** Each fail or unsure verdict is now a `finding` record of the core's assessments connector, with an id (`finding:<rubric>/<subject>#<criterion>`) that survives rewording, renaming and re-assessing, and meta-scoring catalogs it as `Finding` with a `meta-finding` scorecard (`current-question`, `shows-evidence`) that a waiver with an expiry can waive. A verdict's `since` records when its finding was raised, and `seikika assess brief` carries it into the template. **`seikika assess findings`** lists open findings with their owners and states, and with `--changed-since <ref>` exits 1 when a finding closed because its verdict was flipped in place or its assessment deleted rather than by a fresh pass. A new `assess-findings` skill says how to close one.
- **Reserved kinds** are held to their decisions by `reserved::contract` and a released shape written at each release, and `seikika validate` warns (`reserved.deprecated`) about reads of a deprecated reserved field.
