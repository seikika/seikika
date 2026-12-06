---
name: assess-impact
description: >-
  Lists what a rubric edit does to the assessments made with it: each criterion added, removed, renamed, revised or reworded, and how many assessments become due. Use before committing a rubric change, or when a pull request touches a rubric and someone must judge whether a rewording kept its meaning.
---

# seikika assess impact

1. Compare the portal with the branch point of your change.
2. For each `reworded` criterion, read the old and new wording. If it no longer asks what its
   verdicts answered, raise its `revision`; if it means something new, give it a new name instead.
3. For a criterion you renamed, list the old name in `replaces` so its verdicts carry over.
4. Run it again and confirm the due count is what you meant, then `seikika validate`.

```
seikika assess impact .seikika --changed-since origin/main
```

`--base <dir>` compares with another checkout of the portal instead. Rewording keeps verdicts only
for a rubric whose criteria all carry a `revision`; any edit to a rubric without them makes every
assessment made with it due (`rewritten`). Giving every criterion `revision: 1` makes nothing due,
since a verdict without a revision answered the first. A revision that goes down is refused with exit code 1.
`-o json` gives the same report for scripts. Read the rubric's assessments with `seikika assess
check` once the edit is in.
