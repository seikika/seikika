---
"seikika": minor
---

`seikika assess check` runs only the connectors its listing reads: those that create each in-scope rubric's entities and supply the fields its freshness depends on (the subject, the scope field and each criterion's evidence fields), as each kind's `identityFrom` and `sources` declare them, following computed fields through what they read. It names the connectors it leaves out on stderr. On this repository's portal the listing is byte-identical and takes 19 s instead of 148 s with warm builds; a cold run that also tested every crate took 13.5 minutes. A `--queue` or `--campaign` run, a field the manifest doesn't declare, or a computed field that reads related entities still runs every connector.
