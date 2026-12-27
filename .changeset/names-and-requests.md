---
"@seikika/ui": patch
"@seikika/astro-report": patch
"seikika": patch
---

Names where codes stood

- Home calls its results "Results", and the link to the rule that fails most says which scorecard it belongs to.
- Operations names what a failed read affects as the catalog does, and links each connector. It no longer says that there are no problems before every source was counted.
- A request that waits for an approval says who asked and what it is about, in Notifications too.
- Catalog cards write the level of each member beside it. It was only a color.
- `useGridView` returns `changed`, and "Reset columns" shows only then.
- "Skip to search" is the second stop of the Tab key.
- A form for several templates starts with the one that has its name, and calls them by name.
- The skip links can be seen. The header covered them.
- In a portal without standards, the first link that is followed from Home moves the focus to the new page's heading. It was lost, so a keyboard or screen reader started over at the top.
- "Create and request" lists the actions with what each one does. An action has a page of its own with three steps: fill in, review, follow. The review shows every answer, and "Change answers" goes back to the form.
- Search suggestions start with components, say what each one does, and hold at most three of one kind while other kinds match. The number of suggestions is spoken. Results can be narrowed to one kind.
- Search no longer names an owner for a team or a person that has none.
- Enter on a section of the menu that is already open goes into the page.
- Back in Search keeps the kind that the results were narrowed to, and in Notifications the item that was opened. A page that links twice to the same address gets the focus on the link that was used.
- A review that nobody has done yet says "Not assessed" in the list of checks. It said "Failed" there and "awaiting review" below.
- The results name the scorecards that have no results yet and say what is left out of the count. An entity's page keeps them apart from scorecards that do not cover it, which are now "Outside scope" everywhere.
- Refreshing an entity says what happened in place of a snapshot number, and "Review assigned standards" shows only where there is something to decide.
- `@seikika/ui/entity` exports `kindWords`, which says a kind's name the way every page does.
- Home, the check map and the standards pages no longer count a review that nobody has done as a failure. It is "Not assessed" on every page.
- Everything in the catalog is an "entity" on Home and in the check map, which also said "item".
