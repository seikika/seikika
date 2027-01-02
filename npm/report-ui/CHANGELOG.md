# @seikika/astro-report

## 0.12.1

### Patch Changes

- The portal and offline reports share one compiled client in standard builds. The Astro report loads its theme once. Mermaid remains embedded by default. Portal builders can set `SEIKIKA_MERMAID` to `mirror` or `jsdelivr` during `pnpm build` to serve the pinned diagram library separately.

## 0.12.0

### Minor Changes

- An action's form can show fields only under a condition (`allOf` with `if`, `then` and `else`), group them with `x-seikika-sections`, label choices with `enumNames` and suggest entities with `x-seikika-entities`. Lists of choices are checkboxes, lists of text take one entry on each line, and a nested object is a group of fields. `seikika run` and MCP say when an input applies.
  
  A run shows the `links` and `text` of its outputs as results.
- `display.pages` in the portal's manifest places sections on the page of any kind, also one that a package defines. A component receives `fetch`, which asks the portal as the signed-in reader, and a block receives `hide`. `GET /v1/entities/{id}` says whether the caller may see what is kept for the entity's owners, and a surface learns the scope of a limited token. A surface may accept requests of up to 64 MiB with `maxRequestMiB`. A page of documentation shows its front matter, and a decision's status and date stand beside it in the list. An announcement stays the banner when more than 100 unread notifications came after it.

### Patch Changes

- Names where codes stood
  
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
  - The results name the scorecards that have no results yet and say what is left out of the count. An entity's page keeps them apart from scorecards that do not cover it, which are now "Not in scope" everywhere.
  - Refreshing an entity says what happened in place of a snapshot number, and "Review assigned standards" shows only where there is something to decide.
  - `@seikika/ui/entity` exports `kindWords`, which says a kind's name the way every page does.
  - Home, the check map and the standards pages no longer count a review that nobody has done as a failure. It is "Not assessed" on every page.
  - Everything in the catalog is an "entity" on Home and in the check map, which also said "item".
- Updated dependencies
- Updated dependencies
  - @seikika/ui@0.7.0

## 0.11.0

### Minor Changes

- The home page says when what your teams own was last read from its sources (`read_at` in `GET /v1/views/home`). The table of a catalog kind starts higher in the hosted portal, a finished request opens what it made, and `DataGrid` has a `compact` prop. The Backstage package labels direct dependents "Used directly by".
- API pages show an example of each JSON body with a copy button, made from the schema where the author gave none. A `Group` has a `description`, an `email` and `links`, which the Backstage package fills. After you send a request, the page follows it from approval to the checked result. While the portal loads, it shows its name and the page you are opening. Operations lists every entity that names something the catalog lacks, including its owner.
- The hosted portal opens on what your teams own. Search suggests entities, documentation and API operations while you type, and an account menu holds your name, the theme and sign-out. An `owner` field that holds a group or user id names the entity's owner. A page lists the names it uses that are not in the catalog.
- The home page of a portal starts with what needs the reader: approvals, requests that failed, urgent messages, failing rules, and entities of their teams that refer to something missing or deprecated. It also says what was checked and found in good order, and which requests still wait for somebody else. Lifecycles such as `experimental` and `deprecated` stand out in lists and on entity pages. `@seikika/ui/entity` exports `lifecycleTone` for the same purpose.
- The hosted portal works better on a phone: filters open from one button so the list starts on the first screen, and the tables in Operations and Kubernetes become labelled rows. The home page reads up to 1,000 messages and says when older ones were not read. Opening another page loads the newest catalog by itself. When the server is down, the page says when its data was loaded. Documentation pages show their owner and lifecycle, and code blocks have a copy button. A field that lists links shows them as links. The keyboard focus stays in place after a retry, a dismissed announcement and changes in the inbox. Portal setup is listed only for administrators.

### Patch Changes

- The GitHub connector can create a repository from a versioned template as a previewed and approved action. Set `templates` in its configuration. The catalog records the template version each repository came from. Start from `examples/create-service`.
  
  The action run page links to its target in the catalog and to the result in the source system.
- The portal can send notifications by email, to a Slack incoming webhook and to any receiver of signed webhooks. Configure them under `notifications` in the manifest; they need Postgres. A message holds the title and a link, and access is checked again before it is sent. Webhooks reach public addresses only, unless `SEIKIKA_NOTIFY_INTERNAL` allows a host and port. People can mute a connector and turn email off in their notification settings.
- The portal has an inbox. It shows approvals that wait on you, how your action runs ended, and messages from connectors, with read and unread state. People see a notification only while they may view the entity it is about. Set `notify: true` on a connector to let it send. Read the inbox with `seikika notifications`, the `list_notifications` MCP tool or `GET /v1/notifications`.
- In the report, the page of a standard's track, campaign or rubric links back to the list that holds it, from its breadcrumb, its kind and the list beside it, and the menu highlights that list. They used to point at the meta-standard side, which leaves the item out.
- Updated dependencies
- Updated dependencies
- Updated dependencies
- Updated dependencies
- Updated dependencies
  - @seikika/ui@0.6.0

## 0.10.1

### Patch Changes

- Keep entity headings and verification decisions readable throughout the page entrance animation.

## 0.10.0

### Minor Changes

- Compare published checks across federated reports, filter by source fields and trace a result
  back to its publication. Read-only federations with repeated checks open in a searchable
  directory with group comparisons, shareable filters and a link to the operator layout.
- Choose two publications in a federated report to compare matching checks, inspect one-sided coverage and follow each result to its evidence. Save or share the comparison using its URL.
- Explore software from its inventory, follow a record to its checks and available actions,
  and review the standards themselves. Shared findings can verify a static report’s data ID.
  
  Correct the explanation of why a rule needs explicit tests for passing and failing examples.
- Read a scorecard or rule, explore its results and inspect the quality of the definition in three linked views. Keep filters when switching views and trace each failed quality check to its evidence.

### Patch Changes

- Keep shared findings from silently opening on a different edition after a reader downgrade. Limit comparison processing to the selected publications and separate report queries from presentation.
- Updated dependencies
  - @seikika/ui@0.5.3

## 0.9.1

### Patch Changes

- Follow the guide links from package listings, actions, plugins and the server image to find setup instructions. Each guide links back to the corresponding distribution or source.
- Show the Seikika repository and its component scores in the organization report. Federated reports can share repeated field origins within a child publication.
- On phones, open All sections to switch report views. The overview brings check
  outcomes higher on the page and distinguishes unassessed items from failures.
- Updated dependencies
  - @seikika/ui@0.5.2

## 0.9.0

### Minor Changes

- Explore relationships and campaign gaps, save report views locally, compare
  snapshots and print a brief. Keep work checks separate from meta-standards.
  
  Try the public OpenClauseSpec 0.3.0-draft.1 with the independently versioned
  seikika-core library and seikika-verify CLI. See https://seikika.com/start/openclausespec/.
  
  Pass an explicit installer to tools config with --for. In seikika-exec,
  held_before and the first argument of observation now use Option<bool>.
  A historical run with no baseline cannot establish that the action caused
  an observed effect.

### Patch Changes

- Updated dependencies
  - @seikika/ui@0.5.1

## 0.8.0

### Minor Changes

- Browse declared kind relationships from the catalog's Schema map. Open Connections from an entity to follow its visible incoming and outgoing relationships.
- Publish named software inventory collections with shared grid columns and kind-specific cards. Use typed traits to evaluate a shared standard across concrete asset kinds. Declare bounded relationship targets and optional endpoint cardinalities, and navigate imported Backstage dependencies in either direction.
- Reports show what the code is written in. `Language` and `Unit` are listed with the work's kinds rather than in the meta-catalog, because the core now declares them `role: standard` (D01M9EKW8TNHM234TH7H35BRR3J); a scorecard on either is a standard. The overview opens with the share of each language, in Linguist's colours, and names the languages whose files no profile covers. A crate's or package's page says which languages its unit is written in, a language's page shows its place in the whole and links its standards, and the Language list sorts by share.
  
  A kind's `display` takes `sortBy`, the field cards and the grid first sort by (`-share` puts the largest first), and cards now follow the grid's sort. `@seikika/ui` adds `ShareBar` for parts of a whole, a `swatch` on `Badge`, and `sortRows`. Pages of a kind no scorecard rates leave out the scorecard count and level rings.
  
  A field that refers to an entity, such as a unit's primary language, shows the entity's name on cards, in the grid and on its page; `DataValue` takes `entityName` for this. When two kinds link an entity through relations of the same name, its page lists each kind's links separately, titled with the kind. A display label for the inbound side (`^name`) may name a `ref` field as well as a relation.
  
  The `seikika-languages` connector adds `coverage` to each language (`yes`, `missing`, or `not needed` when every file is left out) and `leftOutFiles`, the count of files left out: those an `exclude` entry matches, and generated or `.gitattributes`-vendored files that no dialect names, writes `share` as null for a language none of whose bytes count, such as data and prose, and gives a share below 0.1% to a hundredth instead of rounding it to 0. A language's page names Linguist's generated and vendored counts on their own line, apart from the files left out. Under the language card, the overview says the status and the repository level in one line and links the status card below the inventory.

### Patch Changes

- Reports carry each kind extension's `display` under the kind's `namespaces`, so an extension's fields read in its owner's words: `ocr.reviewedFiles` is "Reviewed by Open Code Review: Reviewed files", not "Ocr reviewed files". On an entity's page, an inbound relation the page does not name reads as the other kind words it and names that kind ("Language · Reviewed file"), after the relations the page names. With both standards and meta-standards in a report, an entity's level counts only the scorecards on its own side, everywhere it is shown: the Overview, its kind's list and roster, and its page's header. A meta-standard that rates a work entity, such as a language profile's own card on Rust, no longer sets its level; the list says which scorecards it sets aside, and the entity's page marks that scorecard's chip "Meta-standard" and lists it last. A scorecard's own level names rank by their height, as their colours do, so Open Code Review's "checklisted" counts as silver rather than gold. The open-code-review package labels a reviewed file's `ocrLanguage` "Language".
- Make portal and report headers more compact on phones and wrap the main navigation. Group the meta-standard views under a disclosure. Keep the report identity and score distributions readable in print while removing screen controls.
- Updated dependencies
  - @seikika/ui@0.5.0

## 0.7.0

### Minor Changes

- Add an optional logo and brand color to portals and generated reports. The logo travels with the report for offline use, and Seikika adapts the navigation marker and header rule for contrast.
- The core resolves every file to a Language and the Units that own it (D01M9CRSW2S96VQCG91H9CDSGZN). Two reserved kinds, `Language` and `Unit`, are fed by the new `seikika-languages` core connector when the manifest has a `languages:` section, which also holds per-language profiles: tools by role and run mode, standards, review checklists, skills and dialects. `seikika resolve PATH` answers for one file, even one that doesn't exist yet, and `seikika skills preflight` starts with that answer. Classification follows GitHub Linguist through the `seikika-linguist` crate.
  
  The `languages` package now adds tokei's counts to the reserved `Language` as `tokei.*` fields instead of declaring its own `Language` kind: read `entity.tokei.code` where you read `entity.code`, and add `languages: {}` to a portal that includes the package. Entity pages show a Language's share, profile and checks, and a Unit's subject and languages.

### Patch Changes

- Updated dependencies
  - @seikika/ui@0.4.2

## 0.6.1

### Patch Changes

- Publish the shared UI components and exports used by Astro Report's provenance and grouped grid views. The Astro integration now resolves to a UI version that supplies those imports in clean consumer installs.
- Updated dependencies
  - @seikika/ui@0.4.1

## 0.6.0

### Minor Changes

- Federated reports can recognise explicitly shared federal standards, show team publications
  alongside the authoritative score, and compare like-for-like scores against a federal fleet.
  The report identifies version or definition drift before showing a comparison.

## 0.5.0

### Minor Changes

- A kind can declare `role: meta` when it holds records about the standards, so its scorecards count as meta-standards (D01M99MSSYG6AVHB0KMES4WRTK9). The meta-scoring package marks `Finding` and `Waiver` that way, and reports mark reserved kinds. The report keeps the two sides apart: a scorecard or rule page lists only cards of its own role and links to the other side, and the overview counts rated entities for the work alone, with a separate progress line under the meta-standards. Entity pages show one small chip per scorecard instead of a single lowest-level badge, and scorecard and rule pages describe themselves with their description, rationale and rules. In the rail, Meta-standards folds and starts closed, the Catalog item opens and closes its kinds, which start open, and a kind filter appears only for long lists. The meta-catalog lists unused reserved kinds at zero. Level bars and counts on the overview and catalog pages link to the list filtered to that level (`?level=`), the filter can be edited from the cards view, and its inputs sit in one row on wide screens.

### Patch Changes

- Updated dependencies
- Updated dependencies
  - @seikika/ui@0.4.0

## 0.4.0

### Minor Changes

- Assessment runs, portal search results, and a team's owned entities use the catalog data grid. Readers group rows, choose columns, and keep that layout in this browser. Levels and recorded results keep their badges. Dates and levels sort in their own order.
- Kinds can declare a `display` block: the summary field, up to eight featured facts with labels and units, and a default grouping. `seikika validate` checks it (`xref.display`), and reports publish each kind's field types with it. A kind's catalog page has cards and a grid; the grid has a menu on each column (sort, filter, group, move, pin, hide), a filter builder whose conditions fit each column's type, and it keeps its filter and sort per list. Entity pages lead with the featured facts. The rail lists each catalog's kinds. Scorecards group by track or kind, which link to their pages. The assessment page shows what was judged, linked to its catalog page, apart from the rubric and the meta-standards that rate the record.
- Reports say which kinds hold the portal's own model (`kinds[kind].model`) and whether each scorecard is a standard or a meta-standard (`scorecards[name].role`). The core works this out from the records that feed each kind, in the same way as `seikika describe portal`. `@seikika/ui` reads these marks through `modelPart`, `kindRole` and `scorecardRole`, and uses kind names only for older reports. A scorecard on a campaign or a track is now a meta-standard everywhere. The rail names each part of the model once: kinds whose tracks, campaigns, scorecards, rubrics or assessments have their own rail item are no longer listed again under Catalog. A federated report's kind pages use the same cards and grid as any other kind, with a Source column and a source picker.

### Patch Changes

- The catalog entity browser is a virtualized data grid. Readers group rows, and add, hide, reorder, resize, and pin columns, including header bands. Source maps and relationship trees stay disclosure tables.
- Updated dependencies
- Updated dependencies
- Updated dependencies
- Updated dependencies
  - @seikika/ui@0.3.0

## 0.3.0

### Minor Changes

- Assign scorecards and rubric assessments to lifecycle stages and inspect the results in the CLI or exported portal. Reuse current criterion judgments across stages.

## 0.2.0

### Minor Changes

- Explore federation sources, team ownership and catalog relationships with reusable disclosure tables and directed graph neighborhoods. Group visible entities by properties and relationships and retain a reader's view across navigation.
- Show configured Cloudflare Cron Triggers alongside Worker deployments in a service environment. Operators can enable the new read with `includeSchedules`.

### Patch Changes

- Preserve federation scope and alias observations, distinguish identically named filters, and find scoped results across live search pages. Report conflicting component publication keys and validate organization inventory in compact reports.
- Updated dependencies
  - @seikika/ui@0.2.0
