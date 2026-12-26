---
"seikika": minor
---

Operations, search, Home and Documentation answer what reviewers of Seikika's own portal could not find out.

- Operations says each problem in a sentence with its next step, and keeps codes and places in a detail. It waits until every source was read before it reports what the catalog lacks, and it names connectors that delivered nothing.
- Items that a source reports and another source leaves out are listed under "Left out of the catalog", with the connectors on both sides. They are no longer counted as problems. `GET /v1/views/ops` has them by kind as `unlisted`.
- Search says how many matches there are when it shows fifty, names assessments and findings after what they judged, shows the owner that the item's own page shows, and asks for a word when it has none.
- Home says how many more things a team answers for because they name no owner. Going back finds the table scrolled to the row that was opened. `DataGrid` does this for a grid with a `place`.
- Notifications keeps older messages open on the way back, and an error stays beside the button that caused it.
- Documentation says how many items of a kind have pages. An address that nothing has is explained.
- The connections page uses names and words where it showed ids and field names.
