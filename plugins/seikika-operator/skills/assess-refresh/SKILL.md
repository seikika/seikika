---
name: assess-refresh
description: >-
  Re-pins an existing assessment to the entity's current version once the sources are re-read and every verdict still holds, recording who checked them. Use when a change made an assessment stale without changing any verdict.
---

# seikika assess refresh

1. Brief the entity and re-read the sources its reasons cite at the current version.
2. If any verdict or reason no longer holds, edit the assessment instead and do not refresh it.
3. Otherwise refresh it, naming yourself, then run `seikika assess check`.

```
seikika assess refresh crate:seikika-api --portal .seikika --skip runner,github-actions --by claude-code
```

The command keeps every verdict and line as written. It updates `subjectHash`, `rubricHash` and `at`, and adds you to `contributors`. The assessment's own review then goes stale, so an independent reviewer sees the change. It refuses a rubric that pins each criterion (`lifecycle`) and an entity with no assessment file. If it fails, read the error: brief and assess the entity, or judge its due criteria again.
