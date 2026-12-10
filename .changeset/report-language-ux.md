---
"seikika": minor
"@seikika/ui": minor
"@seikika/astro-report": minor
---

Reports show what the code is written in. `Language` and `Unit` are listed with the work's kinds rather than in the meta-catalog, because the core now declares them `role: standard` (D01M9EKW8TNHM234TH7H35BRR3J); a scorecard on either is a standard. The overview opens with the share of each language, in Linguist's colours, and names the languages whose files no profile covers. A crate's or package's page says which languages its unit is written in, a language's page shows its place in the whole and links its standards, and the Language list sorts by share.

A kind's `display` takes `sortBy`, the field cards and the grid first sort by (`-share` puts the largest first), and cards now follow the grid's sort. `@seikika/ui` adds `ShareBar` for parts of a whole, a `swatch` on `Badge`, and `sortRows`. Pages of a kind no scorecard rates leave out the scorecard count and level rings.

A field that refers to an entity, such as a unit's primary language, shows the entity's name on cards, in the grid and on its page; `DataValue` takes `entityName` for this. When two kinds link an entity through relations of the same name, its page lists each kind's links separately, titled with the kind. A display label for the inbound side (`^name`) may name a `ref` field as well as a relation.

The `seikika-languages` connector adds `coverage` to each language (`yes`, `missing`, or `not needed` when every file is left out) and `leftOutFiles`, the count of files left out: those an `exclude` entry matches, and generated or `.gitattributes`-vendored files that no dialect names, writes `share` as null for a language none of whose bytes count, such as data and prose, and gives a share below 0.1% to a hundredth instead of rounding it to 0. A language's page names Linguist's generated and vendored counts on their own line, apart from the files left out. Under the language card, the overview says the status and the repository level in one line and links the status card below the inventory.
