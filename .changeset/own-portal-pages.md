---
"seikika": minor
---

Pages of a large catalog open faster. An entity page that uses expressions converted the whole entity again for each one; it now does so once. Record kinds that one connector job prints are read together instead of one run for each.

- The workspace connector's files jobs accept `documents: true` and send the text of Markdown files, so a portal over one repository can show its handbook.
- While sources are still being read, every page says how many and fills in by itself. "Nothing right now", "Not found" and "No entities match" no longer stand for "not read yet". `GET /v1/snapshot` has the count as `reading`, and `unreadable` for administrators.
- Operations opens with its problems, groups ids of one kind that no source lists, and names each source that could not be read with its error. `GET /v1/views/ops` has them as `failed_reads`, and what a connector warned about as `warnings`. Home tells administrators how many there are.
- Going back returns to the same place and link, with the search or filter as it was. Focus stays in the page after an update, a refresh or taking an announcement back.
- An announcement that was not sent keeps its draft, and Notifications says when the list could not be updated.
- Search finds the best match in the whole catalog first, not among the first fifty ids, and shows who answers for each result.
- Taking an announcement back asks once more, since it removes it for everyone.
- An entity's checks no longer count a rule that waits for its first review as failed.
- Documentation is listed by kind.
- A team's page lists everything the team owns, including standards, and matches the count on the home page.
- Long names no longer push search, Operations and entity pages past the edge of a phone, and search shows readable names for entities without a title.
