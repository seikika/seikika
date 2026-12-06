---
date: 2026-12-03
pr: 352
commit: bf8668b995
---

# Light display keys

[entity-pages.md](../design/entity-pages.md) §7 step 3, §4.1. A kind's display now takes `template`,
`about`, `relations`, `questions` and `hide`. The core applies them to the template
(`seikika_model::page::resolve`); the report carries the result as the kind's `page` when a key changes
it, and `GET /v1/entities/{id}/view` always does.

**Fixtures.** Each key has a valid case in `crates/seikika-model/tests/display_keys.rs` and an
invalid one in `crates/seikika-model/tests/failing/display-*.yaml` (six files: inbound and outbound
relations are separate). The resolved page passes the page-spec schema.

**On Seikika for Seikika.** The Crate kind rewords two questions and labels four relations, including
the inbound `^assessesCrate` from the model's Assessment kind. `seikika display show Crate --resolved
--portal .seikika` marks each of those lines with `standards/crates.yaml#/kinds/0/display/…` and leaves
the template's lines bare. The `crate:seikika-model` page shows *What does this crate do?* and *What
does it build on, and what uses it?*, with edges reading *Used by ← crate:seikika-api* and *Mentioned in
← doc:…*; no block raised an error.

**Found while wiring it up.** The docs capture listed the CLI's nested command groups by hand, so the
new `display show` skill did not count towards `cli-skill` until `display` was added to the capture in
`.seikika/seikika.yaml`.
