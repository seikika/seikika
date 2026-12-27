---
id: D01M8T5AEMQYHB9YY2TMV9PYG49
decided: 2026-12-02
---

# An assessor can re-pin an assessment whose verdicts still hold

## Decision Outcome

**`seikika assess refresh <entity> --by <name>` updates an existing assessment's `subjectHash`, `rubricHash` and `at` and adds `<name>` to `contributors`, keeping every verdict as written.** It is for the common case where a change makes an assessment stale without changing any verdict, after the person or agent has re-read the sources. Editing the hash by hand was the only route and the `assess-entity` skill discouraged it, so maintainers did it anyway in several tool calls per assessment. The command records who re-checked, and the assessment's own review goes stale so an independent reviewer sees the change. It refuses rubrics with `lifecycle`, whose criteria pin their own evidence, and entities with no assessment file. When a verdict no longer holds, the assessor edits it instead.

## More Information

**Status:** ✅

**Where:** [plugins/seikika-operator/skills/assess-refresh/SKILL.md](https://github.com/seikika/seikika/blob/ea86fc8e/plugins/seikika-operator/skills/assess-refresh/SKILL.md) · [operators/assessments.md](../../npm/site/src/content/docs/operators/assessments.md)
