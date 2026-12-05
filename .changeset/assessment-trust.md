---
"seikika": minor
"seikika-operator": minor
"meta-scoring": minor
---

Assessments can be checked and rubrics can change without discarding them.

- **Quotes.** A verdict can quote the text it rests on (`quotes: [{path, line, text}]`), and `seikika assess check` refuses a current assessment whose quoted text isn't in the file it names. `assess refresh` refuses to re-pin one whose quotes are gone. A rubric's `requireQuotes: true` makes a quote mandatory. The reserved Assessment kind gains `unquoted` and `unverifiedQuotes`, and meta-scoring's `meta-assessment` gains `quotes-hold` at bronze.
- **Criterion revisions.** Give every criterion of a rubric a `revision` and its verdicts record the revision they answered. Rewording keeps them, a higher revision makes only that criterion due, and a renamed criterion lists its old names in `replaces`. Adding `revision: 1` to an existing rubric makes nothing due. The reserved Assessment kind gains `dueCriteria`, and `rubricCurrent` now means no criterion is due. `seikika validate` reports `rubric.revision` for a rubric with revisions on some criteria only, and `rubric.replaces` for an old name that is still a criterion or is claimed twice.
- **`seikika assess impact`** lists what a rubric edit does to its assessments: each criterion added, removed, renamed, revised or reworded, and how many assessments become due, against `--base <dir>` or the merge base of `--changed-since <ref>`. A new `assess-impact` skill says how to act on rewordings.
- **Reserved kinds** are held to their decisions by `reserved::contract` and a released shape written at each release, and `seikika validate` warns (`reserved.deprecated`) about reads of a deprecated reserved field.
