---
name: assess-findings
description: >-
  Lists the open findings of a portal's assessments (each fail or unsure verdict, with a stable id, its owner and whether it awaits a fresh pass) and, against a git base, how each closed. Use when picking up assessment findings to fix, when deciding whether to waive one, and before pushing a change to assessment files, to check it closed no finding without re-assessing it.
---

# seikika assess findings

1. List the open findings and who owns each.
2. Fix an `open` finding in its subject, then re-assess the subject with `seikika assess brief`.
   The brief keeps each still-failing finding's `since`; drop it from a criterion that now passes.
3. Re-assess a `stale` finding: its subject changed since, perhaps fixing it, but only a fresh
   pass closes it. Answer a `due` finding again under the rubric's current revision.
4. Before pushing, confirm nothing closed without a fresh pass.

```
seikika assess findings .seikika --skip runner,github-actions
seikika assess findings .seikika --skip runner,github-actions --changed-since origin/main
```

A finding's id is `finding:<rubric>/<subject>#<criterion>`, or `#<criterion>/<part>` for a verdict
that names parts; the criterion is its first name, so rewording, renaming and re-assessing keep it.
Its owner is the subject's. With `--changed-since`, a finding closed by a later assessment that
passes it (`passed`) or because its criterion or subject is gone (`retired`, `subject-removed`) is
allowed; one whose verdict was flipped in the same assessment (`edited`) or whose file was deleted
(`deleted`) exits 1. Never flip a verdict to close a finding: re-assess, or accept it with a waiver
on `meta-finding` (`entity:` the finding id, a `decision`, a `reason` and an `expires` day), which
ends like any waiver. `-o json` gives the same report for scripts.
