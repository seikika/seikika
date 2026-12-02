---
name: assess-refresh
description: >-
  Re-pins an existing assessment to the entity's current version once the sources are re-read and every verdict still holds, recording who checked them. Use in a release batch, or when asked to make a stale assessment current, once every verdict still holds.
---

# seikika assess refresh

1. Brief the entity and re-read the sources its reasons cite at the current version.
2. If any verdict or reason no longer holds, edit the assessment instead and do not refresh it.
3. Otherwise refresh it, naming yourself, then run `seikika assess check`.

```
seikika assess refresh crate:seikika-api --portal .seikika --skip runner,github-actions --by claude-code
```

The command keeps every verdict and line as written. It updates `subjectHash`, `rubricHash` and `at`, and adds you to `contributors`. An independent review of the assessment stays current, because a review is pinned to the verdicts, reasons and assessor, not to those fields. A feature change need not refresh: leave its stale assessments for release preflight unless the change falsifies a verdict. It refuses a rubric that pins each criterion (`lifecycle`) and an entity with no assessment file. If it fails, read the error: brief and assess the entity, or judge its due criteria again.
