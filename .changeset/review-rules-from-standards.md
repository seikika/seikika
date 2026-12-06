---
"seikika": minor
"shell": minor
---

`seikika skills compile RECIPE --format review-rule` renders a recipe as a code reviewer's checklist, installed as `NAME.md`. The checklist first lists the rules tools enforce, so the reviewer leaves those alone, then each rubric criterion with its passing and failing examples, then the guide sections. `--check` detects drift as it does for a skill. Point Open Code Review's `.opencodereview/rule.json` at the file to review against the same standard CI and agents use.

The shell package adds a review rubric, `<name>-review`, with five criteria: failure-handling, guarded-side-effects, documented-contract, behaviour-tested and justified-suppressions. `ShellScript` records gain a `hash` of the file's contents, so an assessment under the rubric goes stale when the script changes.
