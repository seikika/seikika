---
"seikika": minor
"open-code-review": minor
---

Add the `open-code-review` standards package. It asks Open Code Review how it would review
each language tokei counts, and whether each rule in `.opencodereview/rule.json` takes effect,
keeps OCR's built-in checklist, says what tools enforce, has an owner and is compiled from the
standards. The tokei connector gains a `source-file` record kind, one per counted file. A
checklist from `seikika skills compile --format review-rule` now says that a failed criterion
blocks the change and any other comment is a suggestion.
