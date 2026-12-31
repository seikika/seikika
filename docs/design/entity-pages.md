# Entity pages: one view model, four ways to shape it

*Status: decided (D01M8YT5VTWYKZC6QMYJVC8XTW3). This document is about the box: how Seikika shows
an entity, and how an operator changes that. It extends [kind display](./kind-display.md)
(D01M8XGKQQY4MWEVQRZFPW3BR0E) and the catalog extension contract in
[`examples/catalog-ui-extensions`](../../examples/catalog-ui-extensions/README.md). §7 records
what is built. The design was prototyped on the real `crate:seikika-api` snapshot and on nine
federated pages built from the `seikika-org` scenarios in
[`examples/enterprise-federation`](../../examples/enterprise-federation/README.md)
([research log](../research-log/2026-12-03-federated-entity-pages.md)).*

---

## 1. Conclusion

**Golden rule: operator enablement.** An operator gets a useful page without writing anything.
Each step toward a custom page is small and keeps the work already done. Forking is a supported
way out, not a rewrite.

Every entity page is built from five parts. Each tier changes only some of them.

| Part | What it is | Who writes it |
|---|---|---|
| **View model** (`seikika.com/view/v1`) | Everything worth showing about one entity, computed in the core: identity, kind, location, facts, standings with the next level and its blockers, sources, relations and mentions | Seikika (Rust). Never the operator |
| **Blocks** | Components with typed parameters, each with a text rendering and a `requires` test: `hero`, `standings`, `next-steps`, `namespaces`, `table`… | Seikika (24 built in) or the operator (tier 3) |
| **Page spec** | YAML: sections, each answering a question, holding blocks | Seikika (templates), package authors (for what they define) or operators |
| **Templates** | Named page specs that ship with Seikika: `guide`, `improve`, `map` | Seikika, in the same YAML operators write |
| **Extensions** | Reviewed code registered at build time: `field`, `layout`, `block`, `page` | Operators (tier 3) |

| Tier | The operator writes | They get | They move up when |
|---|---|---|---|
| **0 · Inferred** | Nothing | The `guide` template filled from the core: facts the scorecards read, code links, next steps, relations, mentions | A label, summary or relation name reads wrong |
| **1 · Light YAML** | `display:` keys on the kind (the crate example has 18 lines) | A different template, the right summary, a "what is this kind" text, featured facts, relation labels, section wording | They need a section the template lacks |
| **2 · Heavy YAML** | `display.page:` (the crate example has 67 lines) | Sections patched by id, any built-in block, CEL values and conditions, tables over list fields | They need a new visual or interaction |
| **3 · Code** | Vue SFCs in `ui/` plus one registration module | New blocks usable from YAML, or a whole page for a kind, still reading the same view model | — (or they arrange the page in code from `seikika display eject`) |

Federation adds no tier and no operator work. In the nine federated examples the operator writes
between zero and three lines. The rest comes from the packages whose owners define each part
(§8).

The `guide` template reads as a report card among the entity's peers
(D01M90WK6MM7DHQVM0M2JER7VBE): About beside Facts, each fact drawn against the rest of its kind
with its better direction and thresholds; a report card of scorecards grouped by who checks them;
and the kind's members, weakest first, beside the page. The report card answers first
(D01M9BNT4X901KKGF2ET68K0TXJ): a one-sentence verdict, then folded rows that open to a ladder of the
scorecard's levels. The next step is said once, as the numbered fix list of `next-steps`, and a
check passes, fails, didn't run or awaits review.

The prototype showed all four tiers on one engine. Tier 1's single `template:` line switches between the three
earlier designs (A guide, B improve, C map). Tier 3 is a page in the operator's own theme, with two new visual
blocks. Three of its five panels are still built-in blocks.

## 2. Principles

1. **Value before configuration.** A kind with no `display` still answers what it is, how it relates,
   how good it is and how to improve it, and where it lives. Tier 0 is judged on those questions, not on
   whether it renders.
2. **Meaning lives in the core; presentation at the edges.** The next level, its blocking rules,
   thresholds, sources, code location and mentions are computed once, in Rust. The page, REST and MCP
   all serve them. No tier works them out again. This repeats the `model_kinds` lesson
   (D01M8Y7GGW77FDT9PYVJ3GN129S), where four places disagreed. The view carries `provisional`:
   a level that rests on checks that did not run shows no medal, everywhere, for the same reason.
3. **Each step up adds to the last.** Tier 1 keys stay valid inside a tier 2 page. Tier 2 YAML can name
   a tier 3 block (`- acme/function-treemap: {}`). Tier 3 code can embed built-in blocks
   (`<SkBlock name="next-steps">`). Moving up never means rewriting.
4. **First-party pages use only public parts.** Templates are page specs written in the YAML operators
   use. The built-in blocks are the components operators import. If Seikika needed a private hook, so would
   every operator who forks.
5. **Display follows definition ownership.** Whoever defines a part ships its display. The kind's package
   shapes the kind, and an extension shapes only its own namespace. The viewing portal's operator arranges
   the result. Later layers win: core inference, then the kind's package, then each extension (scoped to
   `namespaces.<its namespace>`), then the viewing portal's operator, then code. As with field sources,
   `seikika display show Crate --resolved` prints the effective spec and marks where each key came from.
6. **Fail early, degrade per block, never blank.** `seikika validate` checks every block name, parameter,
   field and CEL expression against the kind. At runtime, a block whose `requires` the view doesn't meet is
   left out, and so is a section left empty. A block that throws shows a notice in its own place. A block
   that answers a journey question explains a gap rather than vanishing. *Where does it live?* says that
   no source reports a location, and why.
7. **People and agents read the same page.** Each block has a text rendering, and MCP `entity_view` returns
   the page as Markdown. A page tuned for people also improves agents' answers, and DX
   Benchmarks can measure it.
8. **Arranging in code is a supported exit.** `seikika display eject Crate` writes the resolved page
   as a Vue SFC with one slot per section, which the host still draws from YAML
   (D01M8YZ0QK5J44R9626NKAWVWNG). The view model and the block props are versioned contracts with a
   deprecation window, so an ejected page keeps working as Seikika moves on.
9. **The security model doesn't change.** YAML can't run code: values and conditions are CEL.
   Code is reviewed and bundled at build time, with no remote modules at runtime. The view model is
   built per viewer, after hidden sources are removed. No block, template or extension can show what
   the viewer can't see, because it never receives it. The UI is never the boundary
   ([frontend §3.2](./frontend.md), [federated-storage §6](./federated-storage.md)).
10. **Weight follows impact.** A notice is as loud as its effect on this page. A stale source that
    no fact depends on alone gets a cell in the sources table, not a banner. Sources that agree are
    said to agree once, not on every card.
11. **Keep within the sprawl budget (D45).** There is one engine. Templates are data, and Vue stays the
    only first-party framework. Extensions mount through the framework-neutral `mount(element)` contract,
    so React and Svelte work through adapters, as they do today.

## 3. The view model (`seikika.com/view/v1`)

This is the single object every tier reads, served as `GET /v1/entities/{id}/view` and the MCP
`entity_view` tool, shaped by what the caller may see. The report embeds compact facts per entity
as `views`: the owner, the location's `url` and `from`, and each scorecard's `next` unless it is
`none`. On Seikika for Seikika (2,610 entities) that adds 5.9% to the gzipped report. The contract is
[`entity-view.schema.json`](../../crates/seikika-model/schema/entity-view.schema.json).

**Built (v1).** `id`, `name`, `kind`, `owner`, `location`, `facts`, `fields`, `relations`, and
`standings[]` with `level`, `provisional`, `next` (`unrun`, `top`, `blocked` with the level and the
rules in the way, or `none`) and each rule's outcome, basis, fix and evidence.

**Built (v2, from the federation engine; §7 step 6).** `term`, `sources`, `namespaces`, `reported`,
`results`, `findings` and `foreign`, and `owner.source: steward` with `team`. `freshness`, `missing`,
`typeSkew` and `upgrade` are not built.

| Fact | Rule |
|---|---|
| `owner` | The `ownership` field, else an `owner` field that holds a `group:` or `user:` id, else the kind's `owner`, else the portal's owner, with `source` naming which. Any other `owner` text is not used: an action's `owner` is its publisher ([D01MAR9PRQCEN49DJ3R5G8EBKBF](../decisions/D01MAR9PRQCEN49DJ3R5G8EBKBF.md)) |
| `location` | `sourceUrl`, else `repositoryUrl` (and `path`, `branch`), else `path` inside the portal's `repository` policy (`{url, branch}`). Only `http` and `https` addresses |
| `next` | The report UI's rule, moved to Rust: unrun checks at or below the held level come first; then the failing rules at or below the next level. `waived` passes; `skipped` and `unknown` never block |

The rest of the table is the full design. Items marked **new** are not built yet.

| Part | Contents | Answers |
|---|---|---|
| `kind` | name, title, description, `about` (**new**), count, rank by size (**new**) | What is a crate? |
| `location` (**new**) | repository, revision, path, and how they were found (a declared field, a convention, or the checkout) | Where does it live? |
| `fields`, `fieldMeta` | values; type, label, unit and source of each | Facts |
| `standings[]` | per scorecard: level, `provisional` (unrun checks), `next: {level, blocking[]}` (**new**), rules with `threshold: {field, op, value, actual}` (**new**), structured `evidence[]` with file, line, symbol and value (**new**), `definedAt` (**new**), `measuredBy` (**new**) | How good, on what, from where, how to improve |
| `relations` | in and out by relation name, each with the far end's level and size, plus an optional `weight` (**new**, from a connector) | How it relates |
| `mentions[]` (**new**) | entities of other kinds whose fields name this one, grouped by kind and the field that links them | What else depends on it |
| `peers` | the kind's distribution for featured facts | How it compares |
| `portal`, `term` (**v2**) | the viewing portal; the word shown, its meaning (unique, shared, distinct), steward, aliases per source, and the same id under other terms | Which one is this? |
| `sources[]` (**v2**) | each visible portal reporting the entity: title, team and type, kind it uses, packages and versions, `asOf`, `stale` | Where does this come from? |
| `fieldMeta[].reported` (**v2**) | per field, the value each source reported, and `conflict` | Who says so? Do they agree? |
| `namespaces[]` (**v2**) | per namespace on the entity: owner, package, version per source, fields `missing` in a source's version, `typeSkew` with the rules that read the field | What each team adds |
| `standings[].results[]` (**v2**) | per scorecard, each source's level, version and rules; `agreement`; `upgrade` when a newer version in use elsewhere adds levels | Who measured it, and is it the same? |
| `rules[].threshold` (**v2**) | the check's clauses with bar and actual value; the rule's owner | Why it fails, and who sets the bar |
| `foreign[]`, `findings[]`, `freshness` (**v2**) | an aliased source's own fields; federation findings about visible sources only; the viewer's watermark | What doesn't fit, and how fresh |

v2 is additive: every v1 key keeps its meaning. `standings[].level`, `rules` and `next` are the primary
source's result (the viewing portal's own, else the first), so v1 blocks still work.

Tier 0 inference reads only this: facts are up to four fields the kind's scorecards' rules read, lowest level first
and a rule's `measure` before its `check` (`seikika_model::page::inferred_facts`). Only fields that read as one value
qualify: numbers, yes/no, lists (shown as a count), strings with fixed `values`, and extension fields (`ns.field`) of
those types; identity, summary and restricted (`facet`) fields do not. Facts with no value are named once, "Not
recorded in this snapshot". Field and relation names read as words (`testsPerKloc` → "Tests per kloc"). Code
links come from a `path` field plus the checkout. The summary comes from a `description` field. Next steps come from
`standings[].next`.

## 4. The page spec

```yaml
display:                       # tier 1 keys
  template: guide              # guide | improve | map
  summary: docSummary
  about: {text: …, link: …}
  facts: [{field: codeLines, label: Code, unit: lines}]
  relations: {dependsOn: Builds on, ^dependsOn: Used by, ^assessesCrate: false}
  questions: {what: What does this crate do?}
  hide: [fields]
  page:                        # tier 2
    extends: guide
    sections:
      - id: hotspots           # new section
        after: better
        question: Which functions need work?
        layout: stack          # stack | main-side | halves | thirds
        blocks:
          - table:
              rows: entity.functions
              filter: row.complexity > 15 || row.lines > 80
              columns: [{label: Function, value: row.name, link: source(row.at)}]
      - id: good               # patch an existing section
        blocks: [{verdict: {}}, {standings: {compact: true}}]
      - {id: fields, remove: true}
```

- **Sections** are the unit of patching. Each has a stable `id`, an optional `question` and a `layout`.
  An entry whose `id` already exists replaces those keys. A new `id` goes `after:` a named section.
  `remove: true` drops a section.
- **Blocks** are one-key maps: `{name: params}`. A name containing `/` is an extension block.
- **Expressions** use CEL over `entity`, `view` and `row`, plus display functions: `num`, `source`
  and `standing`. `${…}` interpolates in text, and `when:` hides a block. The core evaluates them, so
  a page, REST and MCP show the same values.

### 4.1 Light keys (tier 1)

Each light key changes one thing about the template's page. The core applies them, so the report,
REST and MCP show the same page, and `seikika display show KIND --resolved` prints the result with the
file that set each key.

| Key | Changes | `seikika validate` rejects (`xref.display` unless noted) |
|---|---|---|
| `template` | The template the page starts from (`guide`) | A template that does not ship |
| `about` | The `about` block's `text` and `link` (else the kind's `description`) | A relative or non-http(s) `link` (`schema`) |
| `relations` | The `relations` block's `labels`: words per relation, `^name` for the inbound side, `false` to leave one out | A relation the kind does not have; a `^name` no kind declares towards this one |
| `through` | Entities reached over several relations, in the `relations` block and on the map: `path`, `label` and `direction` | A step that no kind on the path has (`xref.traverse`) |
| `questions` | A section's question, by section id | A section the template does not have |
| `hide` | Sections left off the page, by id | A section the template does not have |

`through` lists what a reader sees as related although no single relation says so. A Component of the
`backstage` package lists whoever uses its APIs with `{path: [providesApi, ^consumesApi], label: Used
through its APIs, direction: in}`. Each step follows only relations and entities that the reader may
see, so a hidden entity or a hidden API on the way gives nothing away. That is why this is no computed
field: one list of ids would be the same for every reader. The entity view (REST and MCP) carries the
result as `relations.through`. On the map an arrow reads from its start, in the words of the kind that
it starts at: `Order placement: Depends on Payments service`.

`about` and `relations` become the parameters of the block that shows them, so a tier 2 page that
places the block itself can still set them. `summary`, `facts` and `groupBy` stay kind keys, read by
cards and grids as well as pages ([kind-display.md](./kind-display.md)).

## 5. Tier 3: the extension contract, version 2

*Built* (D01M8YZ0QK5J44R9626NKAWVWNG; the types are in
[`contract.ts`](../../npm/report-ui/src/extensions/contract.ts)):

```ts
{ apiVersion: 2, id: "acme/function-treemap", target: "block", kind?: "Crate",
  requires?: ["fields.functions"],
  mount: vueComponent(FunctionTreemap) }  // or any framework through mount(element, props, signal)
{ apiVersion: 2, id: "acme/crate-console", target: "page", kind: "Crate", mount: vueComponent(CrateConsole) }
```

- **Version 1 stays as it is.** `field` and `layout` keep their meaning. A kind takes a page or a
  v1 layout, not both; when both are registered, both are dropped.
- **A block** is placed by a page spec as `{acme/function-treemap: params}`. It mounts in its own
  shadow root and receives the entity id, kind, locale, time zone, the entity's `fields`, the view's
  `owner` and `location`, `num`, and its `params` with each `${…}` already evaluated by the core.
  The host leaves it out of an entity that lacks a `requires` field. `validate` cannot check
  `requires`, because the module is bundled after the manifest is read, so the check is at runtime.
- **Asking the portal** (D01MATS2NYFCHPM0EMMPC1A7NGC). In a served portal the props have `fetch(path, init)`, which sends the
  request to the portal's own origin as the signed-in reader, with what a change needs, and refuses another origin.
  In a report file it is `undefined`. A block also has `hide()`. After it, the block is gone, and so is its section
  when that has no other block. Returning `false` from `mount` does the same at once.
- **A page** renders one native `<slot name="SECTION">` per section of the kind's resolved page,
  and the host draws each section into its slot. It receives the block props plus `sections`. A
  page that renders a missing, extra or duplicate slot falls back to the standard page, so a page
  spec edit can never hide a section. To leave a section out, the kind's `hide` key removes it
  from the page and from `sections`.
- **The text form for agents is the block's `text` parameter.** The core evaluates it like any
  other, and MCP `entity_view` and `display preview -o md` print it in the block's place. A block
  without one shows as a placeholder naming it. There is no `text` function: it would run
  extension code in the core. The core cannot see the UI's registry, so the text is printed even
  where the UI leaves the block out (a build without the module, or an entity without a `requires`
  field); a `when` on the block hides it in both.
- **Packaging is unchanged.** The module is registered at build time, with `SEIKIKA_UI_EXTENSIONS` or
  the Astro integration's `extensions`. It works in the portal, the Astro report and the offline HTML.

## 6. Tools that make each tier safe

| Command | Tier | Does |
|---|---|---|
| `seikika validate` | 1–3 | Checks block names, parameters and fields, and type-checks CEL against the kind, including `${…}` in an extension block's parameters |
| `seikika display show KIND --resolved` | 0–2 | Prints the effective page spec, marking which layer set each key |
| `seikika display preview KIND --entity ID [-o html\|md]` | 0–3 | Renders one page from the snapshot or fixtures, for review and diffs |
| `seikika display eject KIND` | 2→3 | Writes the resolved page as a Vue SFC with one native slot per section, for a version 2 page |
| Storybook | 0–3 | One story per kind and template from fixtures. Story tests assert that each journey question has a section |

## 7. Order of work, each with an exit check

Steps 1 to 6 are built. Each later step lands as its own pull request on top of the last.

1. **View model in the core.** The REST, MCP and report outputs carry `view/v1`, and today's entity page reads it with
   no visual change. *Exit:* contract tests and a round trip against the reference portal.
2. **Blocks and the `guide` template replace the entity page (tier 0).** *Exit:* with no `display`, the S4S
   crate page has a section for each journey question, and the level shown matches the report.
   *Built:* the `guide` template is YAML in [`crates/seikika-model/pages/`](../../crates/seikika-model/pages/guide.yaml),
   checked against the page-spec schema (`$defs/page`). The report carries it as `pageTemplates`
   and the full view as `page`. The report UI lays out the body from it with nine blocks (`about`,
   `facts`, `standings`, `next-steps`, `relations`, `context`, `location`, `actions`, `fields`),
   each with a `requires` test and its own error boundary. The existing components are wrapped,
   not rewritten, so levels, unrun checks, comparisons and federated observations read as before.
   A kind with a v1 `layout` extension, and a report from before page specs, keep the old layout.
3. **Light keys and their validation (tier 1).** *Exit:* each key has a valid and an invalid fixture, and
   `display show --resolved` marks where each key came from.
   *Built:* `template`, `about`, `relations`, `questions` and `hide` (§4.1). The core resolves them
   (`seikika_model::page::resolve`); the report carries a kind's resolved `page` when its keys change
   the template, and the full view always does. Valid fixtures are in
   `crates/seikika-model/tests/display_keys.rs`, and one invalid case per key is in the model
   crate's misconfigured-manifest corpus.
   Seikika for Seikika's Crate kind uses `questions` and `relations`.
4. **Page specs, CEL display functions and preview (tier 2).** *Exit:* the `improve` and `map` templates are YAML
   and pass the same story tests.
   *Built:* a kind's `display.page` extends a template and patches its sections by id (§4); the
   core resolves it with the light keys and records which entry set each part, so
   `display show --resolved` marks it. Two blocks read display expressions: `table` (`rows`,
   `filter`, `sort`, `desc`, `limit` up to 50, and `columns` of `label`, `value` and `link`) and
   `note` (text with `${…}`); `when` hides any block. `seikika validate` checks that each
   expression parses, reads only `entity` and `view` (and `row` only in a table's `filter`, `sort`
   and columns) and reads only the kind's declared fields, including `${…}` in a tier 1 `about`. It
   also checks a table's and a note's parameters and rejects unknown templates, sections and blocks.
   A `sort` orders numbers, then text, then nothing. The core
   evaluates each page once per entity into the view's `blocks`, keyed `section/index`, as filled-in
   `params`, `{hidden: true}` or an `error` the page shows in the block's place. The report UI,
   MCP `entity_view` (the page as Markdown, one heading per section question) and
   `seikika display preview KIND --entity ID [-o md|json|html]` all read those values. A table
   link must be http(s); the UI drops any other, including from a federated report. Seikika for
   Seikika's Crate kind adds a *Where is the code hardest to change?* section that lists its most
   complex functions, each linked to its line. Storybook renders the same crate under `guide`,
   `improve` and `map`, and the probe checks each template's journey sections and order.
5. **Extension contract v2 and `eject` (tier 3).** *Exit:* the catalog-ui-extensions example adds one block
   used from YAML and one page, in Vue and React. An ejected page renders identically to its YAML source.
   *Built:* the contract in §5. The example adds `example/permission-list`, a React block that the
   GitHubApp page spec places in a new section with a `text` form, and `example/app-page`, a Vue
   page that puts those sections in two columns; `catalog-extensions.mjs` checks both in the built
   report. `seikika display eject KIND` prints the page as a component, and Seikika for Seikika's
   Crate page is ejected into a Storybook story: a test keeps the file equal to what `eject`
   prints, and the probe checks that each section lands in its own slot, in order.
6. **Federated views (v2 keys, ownership-scoped display, the six federation blocks).** *Exit:* each
   `examples/enterprise-federation` scenario renders a page per view entity with no block errors.
   `validate` rejects an extension display outside its namespace. A structural test shows that no hidden
   source appears in any restricted viewer's view model.
   *Built* (D01M8Z270N9Z9DDGHZ40NDTXJJ7): `seikika_api::view::federated::federated_report` turns the federation engine's output
   for one viewing portal into a report with the v2 view keys: `term`, `sources`, `namespaces`,
   `reported`, `results` with agreement, `findings`, `foreign`, and `next` from the primary source's
   rules. For a restricted viewer, `seikika_org::evaluate_visible` first removes the hidden portals
   and every portal composed through them, so no count, term meaning, finding or score is computed
   from them. The result records what it leaves out, and the builder takes the viewer's hidden set
   from it, so the two can't be mismatched; it then filters again by source path, and a source is
   visible only when every portal on its path is. Where sources run different versions of an extension or a
   scorecard, each namespace card reads its definition from the entity's own sources, with the
   version each runs, and each level is read against the scorecard definition that produced it.
   An aliased record is read by its own id in its source. The owner is the
   term's steward when it has one (`source: steward`), with the `team` whose portal reports the entity.
   A kind extension's `display` (label and facts) may name only its own namespace's fields, and a
   manifest's top-level `display` sets `focus` and `namespaces.order`/`hide`; `validate` rejects
   facts from another namespace and a hidden focus. Five blocks join the `guide` template:
   `term-note`, `namespaces`, `facet`, `findings` and `sources`. Each requires its v2 key, so a lone
   portal's page is unchanged. `standings` says whether sources agree, and `next-steps` names who
   sets each bar. The Markdown text form prints every new block, the sources' disagreements and
   agreement, and the team where it isn't the owner. `tests/federated_pages.rs` checks that the 135
   pages of the 16 scenarios' 26 parent views match the schema, that no restricted viewer's page,
   page id or finding text names a hidden portal, that counts and term meanings leave hidden
   portals out, that each source shows the version it runs, that an aliased record keeps its own
   fields and results, that a conflict shows on its own entity only, and that the text form reads
   as the page does. Storybook renders one page per level in §8.1 and all 152 pages of the
   fixture (the parent views plus three acquisition reports: commerce, ci-platform and a viewer
   without design-system), and the probe checks each level's reader task and that no page shows a
   block error.
   *Not built:* `freshness`, because the scenarios carry no clock; the `facets.<kind>` display key
   (a facet lists the source's own fields by name); and federation keys in a served portal's pages
   (step 8). Version skew is deferred (appendix).

8. **Federated pages in `seikika report --tree`.** A root portal with components composes its tree
   with the same engine the scenarios run (`seikika_derive::compose::compose_view`, the root's view only) and
   publishes `federated`: each listed entity's v2 keys once in `pages`, and, by source path and the
   source's own id, the page index and the results of the scorecards that source runs. The report UI
   lays each page over the entity it flattens from that source, so a component's entity shows its
   term, every reporting portal with its package versions, the namespace cards, agreement and
   findings. The CLI reads package versions from `{package: …}` includes and from included files
   below a `seikika-package.yaml`. Restricted (`facet`) fields are removed before composing, as the
   offline report removes them. Exit check: `tests/org_full_stack.rs` compares what each entity's
   page says (term and meaning, reporting kinds, namespace versions, per-card agreement, findings,
   reported fields) between `report --tree` and the in-memory harness for seven scenarios, including
   twelve copies of a full-stack squad; `tests/component_tree.rs` checks that a component's
   restricted field never reaches the parent's keys, and a tree 150 portals deep stays under the
   publication size limit because pages are shared rather than repeated per source.
   *Not built:* the served portal. `seikika serve` with `reportSources` has only its children's
   published reports, not their manifests, so it cannot compose terms or package versions; a parent
   page there shows each source's own keys. Composing from published reports would need every report
   to carry its kind, extension and scorecard definitions.

## 8. Federation: pages for entities that many portals describe

**Conclusion: the framework holds.** Five changes make it work for federated entities, and none adds a
tier or operator configuration:
- blocks declare `requires`;
- display follows definition ownership;
- the view model grows the additive v2 keys in §3;
- six blocks are added;
- the view is built per viewer.

The nine federated examples need zero to three lines of operator YAML each.

### 8.1 Levels of federation, and what each page needs

| Level | Example (scenario · portal · entity) | What the reader must learn | Blocks that answer it | Operator YAML |
|---|---|---|---|---|
| 0 · lone portal | the crate pages (tiers 0–3) | as before | as before; federation blocks drop out | 0 |
| 1 · leaf portal with others' extensions | acquisition · commerce · `checkout-web` | Which facts come from other teams' packages, and who sets each bar | `namespaces` (one card per extension, with owner and version); `next-steps` names the rule's owner | 2 (`namespaces.order`) |
| 2 · horizontal portal | acquisition · ci-platform · `checkout-web` | Our namespace first; everything else for context | `focus: ci` puts the card first and in the glance | 3 (`focus`, one question) |
| 3 · parent view | acquisition · enterprise · `checkout-web`; functional · engineering · `checkout-api` | Who reported what; whether they agree; how fresh it is | `sources`, per-source `standings` with agreement, `freshness` when it matters | 0 |
| 4 · aliased kind | acquisition · enterprise · `workload:dashboard` | Kumo calls it a Workload; which fields are Kumo's own; why there is no code link | `term-note`, `facet`, `location` explaining the gap, `findings` (`term.steward`) | 0 |
| 4 · version skew (deferred) | version-skew · company · `fin/ledger` | `ci.provenance` is "not in ci 1.4.0", not "—"; ci 2.0.0 adds gold | `namespaces` (missing per version), `standings.upgrade`, a next step to upgrade | 0 |
| 4 · breaking change | version-skew · preview · `fin/ledger` | `ci.minutes` becomes a string in ci 3.0.0-draft, and CI baseline's *fast* rule reads it | `namespaces` (`typeSkew` with the rules that read the field), `findings` | 0 |
| 4 · distinct terms | monorepo-components · company · `component:button` | This is ui-kit's Component; mobile's Components share the id; nobody has said whether they're the same | hero qualifier, `term-note` (honest about the open `term.near`) | 0 |
| 4 · restricted viewer | acquisition · enterprise · `checkout-web`, design-system hidden | Nothing that reveals the hidden source | none: the view model never contains it | 0 |

### 8.2 Display follows definition ownership

```yaml
# in the ci package (owner ci-platform): may only shape namespaces.ci
kindExtensions:
  - kind: Service
    namespace: ci
    display:
      label: CI pipeline
      facts: [{field: minutes, label: Pipeline time, unit: min}, {field: signed, label: Signed artifacts}]
# in the viewing portal's manifest (its operator): arranges, never redefines
display:
  focus: ci                     # level 2: our namespace first
  namespaces: {order: [design, ci], hide: []}
  pages:                        # sections on the page of a kind that a package defines
    Service:
      sections:
      - {id: feedback, after: good, question: What do people say?, blocks: [{acme/feedback: {}}]}
```

| Layer | Written by | May set |
|---|---|---|
| core inference | Seikika | everything, as defaults |
| kind's package | the kind's owner: the steward for a shared term, or the qualifier's owner for a distinct one | the kind's keys (`summary`, `about`, `facts`, `relations`, `page`) |
| extension packages | each namespace owner | `namespaces.<their namespace>` only; `validate` rejects anything else |
| an aliased source's kind package | that kind's owner | `facets.<their kind>`: how their own fields read on the steward's page |
| viewing portal | its operator | everything, including `focus`, `namespaces.order`/`hide` and `pages` |
| code | the viewing portal's operator | blocks and pages (tier 3) |

`display.pages.KIND` takes `extends` and `sections`, and patches the page after the kind's own `display.page`, as one
more `page` in the same words (D01MATS2NYFCHPM0EMMPC1A7NGC). `validate` names what the operator wrote, such as
`/display/pages/Service/sections/0/after`.

The viewing portal's packages count, as well as the sources'. Kumo's `dashboard` gets the CTO
office's Service display even though Kumo doesn't include the catalog package.

A repository report carries each extension's `display` under the kind's `namespaces`, so its
fields read in the owner's words wherever they are listed: `ocr.reviewedFiles` is "Reviewed by
Open Code Review: Reviewed files", the fact's label after the namespace's, and a field without a
fact label falls back to its own words after the namespace's label. On a page, an inbound relation
the page gives no words reads as the linking kind's own `display.relations` words it, with that
kind's title, after the relations the page names.

### 8.3 What the pressure test found, and what changed

Each example was rendered twice: on the crate-era prototype engine and on the revised one.

| # | Found on | Before | Change |
|---|---|---|---|
| 1 | all nine | Two blocks threw on every page (no `kind.rank`). A null location blanked two pages entirely | `requires` per block; empty sections dropped; an error boundary per block |
| 2 | all with extensions | Inference matched `entity.\w+`, so every namespaced fact was lost | Inference reads dotted paths; namespaced facts go to their owner's card, not the kind's facts |
| 3 | enterprise, functional | One source's level shown as if it were the only one | `results[]` per source, with agreement; said once when every card agrees |
| 4 | all with scorecards | Next steps had a title and no text: the scenarios have no `fix` | The core parses the check into clauses with bar and actual (`ci.minutes is 14; the rule needs ≤ 10`) and names who set the bar |
| 5 | alias | Kumo's `deploysPerWeek`, `frontend` and `name` were dropped; the location rows were blank; "Cargo.toml" was offered | `facet` keeps a source's own fields under its own name; `location` explains the gap; files come from the view, not the block |
| 6 | skew | `ci.provenance` read as "—" | "not in ci 1.4.0", and an upgrade step, because ci 2.0.0 (used by search and storefront) adds gold |
| 7 | breaking | Nothing showed the type change | The field shows the change, the version that makes it, and the rules that read it |
| 8 | distinct | "Component" with no owner; the same-id Components unmentioned | Hero qualifier and `term-note`. The first draft called Components "a different concept". The open `term.near` finding says nobody has decided, so the note now says that |
| 9 | enterprise | A banner for design-system's stale data, though commerce reports the same facts, fresh | The banner shows only when a fact depends on stale data alone (principle 10) |
| 10 | restricted | v1 didn't leak, but only because it showed nothing federated | The engine evaluates without the hidden sources, and the builder filters again by source path, including findings that name them; the watermark is the viewer's own |
| 11 | ci-platform | No page says who owns the entity: rule owner, namespace owner and entity owner are three different groups | The hero shows `team` where the kind has one. The scenarios don't model entity ownership (§9) |
| 12 | crate (regression) | — | The crate pages render as before, except that the not-in-scope scorecard folds into one line, which is better there too |

A leak test has to be structural. In acquisition, the `design-system` scorecard shares its name with
the hidden `design-system` portal, so grepping the page for the name proves nothing. The check is
that no `sources`, `findings`, `freshness` or `reported` entry names a hidden source. The namespace
owner `group:design-system` stays visible, because visibility hides portals, not package owners.

## 9. Open questions

- Whether `mentions` should become relations in the manifest, declared by the kinds that hold the
  field, or stay inferred by identity.
- Where the code location for kinds without a `path` comes from: a declared `location` mapping, or the
  connector.
- Whether tier 1 and 2 changes should go through the operator SDLC as a reviewed page diff
  (`plan` showing which pages change), as manifest changes do.
- **Entity ownership in federation.** The view's `owner` follows the `ownership` field, the kind and
  the portal. Who owns an entity that several portals report is not settled: it should be a core
  field of the steward's kind, not a per-portal display choice.
- **Relations contributed by extensions** are not supported (federation keeps relations in the base
  kind). A namespace card can show a reference field, not a graph edge.
- Per-entity overrides, for example one crate with a hand-written section. This is not proposed: it
  breaks "pages follow the kind".

## Sources

- [kind-display.md](./kind-display.md): `display.summary`, `facts` and `groupBy`, decided.
- [frontend.md](./frontend.md): extension packaging, security, the framework choice (D01M8A5518E6GYEY9EG8Z7FPXK2).
- [catalog-ui-extensions](../../examples/catalog-ui-extensions/README.md) and
  [`contract.ts`](../../npm/report-ui/src/extensions/contract.ts): today's v1 `field` and `layout` contract.
- D01M8Y7GGW77FDT9PYVJ3GN129S: one core definition of model kinds, the precedent for principle 2.
- [federation.md](./federation.md), [enterprise-federation.md](./enterprise-federation.md) and
  [federated-storage.md](./federated-storage.md): terms, namespaces, findings, visibility and freshness.
- Federation data: the `seikika-org` harness output (`cargo run -p seikika-org --example org`) for the
  acquisition, version-skew, monorepo-components and functional scenarios. `asOf` and `stale` are
  simulated, because the harness has no clock. The package `display` keys used there are proposed, not in the
  scenarios.
- Data: the S4S tree report at `e787671`. Use-site weights were measured with `grep` over `crates/seikika-api/src`.

## Appendix: deferred

- **Personas** (an idea, not designed). A persona would swap the view model a page reads, or the
  page spec that arranges it, for one cut to a kind of viewer. Seikika could ship a few, as it
  ships templates. A scorecard's reader would see its results first. Its author would see how
  well-made it is first, and an agent would get the whole view. Sections are already keyed by
  question and blocks by name, so a persona can reorder, hide or add them without a second
  engine. The idea came up while laying out pages for the kinds Seikika ships, where a kind's own
  section comes first and how well-made it is comes last.

- **Version skew** between sources (`namespaces[].missing`, `typeSkew`, `standings[].upgrade`, the
  breaking-change example). It affects more than the view model, so it gets its own design
  (D01M8YT5VTWYKZC6QMYJVC8XTW3).
