---
"seikika": patch
---

Portals that read Backstage catalog files:

- Each entity names its file in `backstage.io/managed-by-location`.
- A `Location` that names a missing file, or nothing at all, makes the read incomplete, so the alert fires. What its repository declared before stays, as in Backstage. It was removed with only a line in the log, and another repository could take it.
- When one file declares an entity twice, the last one counts, as in Backstage. It was the first.
- A broken `Location` no longer holds up edits of the files it names, or the removal of people whose files are there.
- Which repository holds an entity is kept over an upgrade and over a change of the connector's settings. A connector gets its earlier cursor as `previous_state` in `welcome`.
