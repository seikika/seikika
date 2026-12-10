---
"seikika": minor
"@seikika/astro-report": patch
"open-code-review": patch
---

Reports carry each kind extension's `display` under the kind's `namespaces`, so an extension's fields read in its owner's words: `ocr.reviewedFiles` is "Reviewed by Open Code Review: Reviewed files", not "Ocr reviewed files". On an entity's page, an inbound relation the page does not name reads as the other kind words it and names that kind ("Language · Reviewed file"), after the relations the page names. With both standards and meta-standards in a report, an entity's level counts only the scorecards on its own side, everywhere it is shown: the Overview, its kind's list and roster, and its page's header. A meta-standard that rates a work entity, such as a language profile's own card on Rust, no longer sets its level; the list says which scorecards it sets aside, and the entity's page marks that scorecard's chip "Meta-standard" and lists it last. A scorecard's own level names rank by their height, as their colours do, so Open Code Review's "checklisted" counts as silver rather than gold. The open-code-review package labels a reviewed file's `ocrLanguage` "Language".
