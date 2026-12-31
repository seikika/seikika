# Reserved kinds: what the core owns, what packages judge

*Status: decided (D01M91JBXQ58ZQ5ECCKPE4DJB9W, D01M91JBYV2Z4TGTJ6YQ1XVXJ61,
D01M91JBZYCJTWTDF6KFTVT5YPK, D01M91JC11SHN4M9K4K4T60AV3Q); being built on a long-running branch,
§7 records what is built. This document is about the box: which kinds Seikika itself carries and
remembers, and how packages, the `meta-scoring` tool among them, extend them. It supersedes the
inference in [D01M8Y7GGW77FDT9PYVJ3GN129S](../decisions/D01M8Y7GGW77FDT9PYVJ3GN129S.md) and
changes [meta-standards.md](./meta-standards.md) and [meta-catalog.md](./meta-catalog.md). It was
designed over eight rounds of page mocks on the Seikika for Seikika and reference-portal snapshots
([research log](../research-log/2026-12-04-reserved-kinds.md)).*

---

## 1. Conclusion

**The core decides what a reserved kind is; packages decide what a good one is.** Seikika declares
fifteen kinds in every portal and owns their shape. A meta-standards package such as `meta-scoring`
is a recommended set of opinions about them: scorecards, rubrics and the signals they read. A team
may fork it, replace it or leave it out, and a scorecard still means the same thing to the data
model, the API and the UI.

| Party | Owns | Can't |
|---|---|---|
| Seikika core | Each reserved kind's name and id prefix, the records that feed it, its facts, relations, model part and page; the OpenFGA `user` and `group` types and their tuples | Remove or retype a field in place (§2.2) |
| A meta-standards package | Scorecards and rubrics over reserved kinds; signals in its own namespace; its tracks and campaigns | Declare a reserved kind, add un-namespaced fields, change how the UI treats one |
| Operator | Namespaced fields, more sources, bindings for `User` and `Group`, its own standards, which meta-standards package to use, the page's arrangement | Everything a package can't, and rewording shipped questions |

**The core measures, packages judge.** `titleChars` is a fact; "a title over 60 characters is too
long" is an opinion.

## 2. The list, and the rules

### 2.1 Fifteen kinds, kept few on purpose

| Kind | Id | Fed by | Part |
|---|---|---|---|
| `Portal` | `portal:<name>` | the core: the portal describing itself | model |
| `Scorecard` | `scorecard:<portal>/<name>` | the core | model |
| `Rule` | `rule:<portal>/<scorecard>/<name>` | the core | model |
| `Kind` | `kind:<portal>/<Kind>` | the core | model |
| `Field` | `field:<portal>/<Kind>.<field>` | the core | model |
| `PortalConnector` | `connector:<portal>/<name>` | the core | model |
| `Rubric` | `rubric:<portal>/<name>` | the core | model |
| `Track` | `track:<portal>/<name>` | the core | model |
| `Campaign` | `campaign:<portal>/<name>` | the core | model |
| `Assessment` | `assessment:<rubric>/<entity>` | the core, from the portal's assessment files | model |
| `Action` | `action:<portal>/<name>` | the core, from `actions` and federated offers | access |
| `User` | `user:<login>` | connectors the portal binds | access |
| `Group` | `group:<slug>` | connectors the portal binds | access |
| `Language` | `language:<slug>` | the core's `seikika-languages` connector, when the manifest has `languages` | files |
| `Unit` | `unit:<ecosystem>/<path>` | the same connector | files |

`Language` and `Unit` answer what a file is, what owns it and what checks it
([D01M9CRSW2S96VQCG91H9CDSGZN](../decisions/D01M9CRSW2S96VQCG91H9CDSGZN.md),
[file-resolution.md](file-resolution.md)). Without a `languages` section they take native values
only, as `Group` and `User` do unbound.

**Not reserved:** `Waiver`, `Service`, `Repository`, `Forge` and every other kind. Defaults for them
ship as packages. A kind joins the list only when core code depends on what it means.

A kind that is not reserved but holds records about the standards, such as a package's `Waiver` or
`Finding`, declares `role: meta`. Its scorecards are then meta-standards, like those over the reserved
kinds, and reports list it in the meta-catalog ([D01M99MSSYG6AVHB0KMES4WRTK9](../decisions/D01M99MSSYG6AVHB0KMES4WRTK9.md)).

A reserved kind is meta unless the core declares it `role: standard`. `Language` and `Unit` do,
because they describe the work: reports list them in the work's catalog and on the overview, and a
scorecard on either is a standard ([D01M9EKW8TNHM234TH7H35BRR3J](../decisions/D01M9EKW8TNHM234TH7H35BRR3J.md)).

A scorecard can declare its own `role` when it rates the other side of its kind. `meta-language`
rates Language entities but asks whether the portal's profiles give each language standards, so it
declares `role: meta`. Without a `role`, a scorecard takes its kind's
([D01M9G81BV4VF2JAF993WB1PPG1](../decisions/D01M9G81BV4VF2JAF993WB1PPG1.md)).

Readers apply the same split to levels. An entity's level counts only the scorecards on its kind's
side, wherever the report shows it: Rust's comes from the standards that rate it, not from
`meta-language`. The Language list names the scorecards it sets aside. On Rust's page,
`meta-language` keeps its chip, marked "Meta-standard" and listed last.

### 2.2 Open to extension, closed to destruction

| Change | Allowed? | How, or the `validate` code |
|---|---|---|
| Add fields | Yes | `kindExtensions`, namespaced; CEL reads `entity.<ns>.<field>` |
| Feed more data into its entities | Yes | An extension's `map` rules; they can't create entities |
| Bind a connector to `User` or `Group` | Yes | A kind entry with the reserved name and no `fields` |
| Relate your kind to it | Yes | Declare the relation on your kind |
| Rate or judge it | Yes | Your own scorecards, rubrics, campaigns, waivers |
| Show your fields | Yes | The extension's `display` |
| Declare or redeclare it | No | `reserved.redeclared` |
| Bind a core-fed kind | No | `reserved.bound` |
| Close it | No | only its declaration may |
| A namespace shadowing a field, or named `id` or `seikika` | No | `extension.namespace`, `extension.reserved` |

Seikika itself changes a reserved kind by expand, migrate, contract: add the new field, mark the
old one `deprecated` for at least one minor release while `validate` warns its readers
(`reserved.deprecated`), and remove it only in a major release. A type never changes in place.

## 3. Group, User and Action

### 3.1 Group: one kind for every org structure

The sixteen federation scenarios (`examples/enterprise-federation/orgs`) model many org structures:
hierarchies, matrices, guilds and chapters, Team Topologies, holacracy circles, divisions, holding
companies, acquisitions. One reporting line plus typed lines outside it covers all of them:

| Field or relation | Holds | Covers |
|---|---|---|
| `description`, `email`, `links` | what the group is for, its shared address and its pages, such as a chat channel | whom to ask, and how |
| `type` | `leadership`, `division`, `function`, `stream-aligned`, `platform`, `enabling`, `complicated-subsystem`, `community`, `acquired`, or another word | what kind of group it is |
| `parent` → Group | the reporting line | hierarchies, tribes, circles |
| `members` | user logins | direct membership |
| `memberGroups` → Group | groups whose members also belong | guilds and chapters drawn from squads |
| `collaboratesWith`, `consumes`, `facilitatedBy` → Group | Team Topologies interaction modes | collaboration, x-as-a-service, facilitating |
| `dottedLineTo`, `reportsTo` → Group | lines beside `parent` | matrices, holacracy's extra reporting |
| `externalIds` | `github:acme/payments`, `gitlab:acme/web`, a SCIM id | matching CODEOWNERS and forge teams |

### 3.2 Tuples the core emits

When the portal's model has the types, the core emits, and portals stop writing:

| Tuple | From |
|---|---|
| `user:<login>` `member` `group:<g>` | `Group.members` |
| `group:<child>#member` `member` `group:<parent>` | `Group.parent` |
| `group:<g>#member` `member` `group:<guild>` | `Group.memberGroups` of the guild |
| `group:<g>` `owner` `<entity>` | an `authority` field whose status is verified or inferred (D17), when the entity's type defines `owner` |

Interaction relations emit nothing: a dotted line grants no access until a model says it does.

### 3.3 Action

An action becomes an entity with the id the UI already uses. Its permission check does not change:
the action's `permission` on the target entity, at preview and again at dispatch. Runs stay out of
the catalog: there are too many, and a served portal lists them on the action's page.

## 4. Meta-standards as a package

| Today in `meta-scoring` | Goes to |
|---|---|
| The declarations of the ten model kinds | the core |
| The `meta-catalog` and `meta-assessments` connectors | the core feeds its own kinds |
| 174 of the 202 fields its kinds declared | the core, as facts |
| 16 scorecards and 3 rubrics | stay |
| `Waiver` and `meta-waiver` | stay, with a connector of its own; `Waiver` declares `role: meta` |
| 28 signal fields | stay, as `meta.*` |

| Signal fields | Made by |
|---|---|
| `Scorecard`, `Rubric`, `Portal`: `reviewState`, `reviewVerified`, `reviewFailing`, `reviewUnsure`, `reviewUncited`, `reviewRubricHash` | CEL, and a hash the signals tool reports |
| `Rule.fixNamesPlace`, `Rule.evidenceTracksCheck` | CEL |
| `Rubric.notOneQuestion`, `alwaysPass`, `deterministicCandidates`, `determinismHints` | `seikika-meta-signals` |
| `Portal.gatedBy`, `metaLevels`, `atNone`, `inReview`, `deferredToJudgement`, `deterministicCandidates` | `seikika-meta-signals`, CEL for `inReview` |

`seikika-meta-signals` is a tool in the box's sense: it reads a portal directory and prints NDJSON
records, and gives the same output when run by hand. Ids of scorecards, rules and rubrics don't
change, so baselines and campaigns keep their history.

## 5. Pages: layers that survive each other

| Layer | Written by | Does |
|---|---|---|
| `guide` | Seikika | the questions every entity answers |
| `model` | Seikika | extends `guide` for reserved kinds: the kind's own section first, how well-made it is last |
| the kind's own section | Seikika | section `own`: a scorecard's results, a kind's roster, a group's ownership |
| namespace display | each namespace's owner | labels and facts for its own fields |
| arrangement | operator | add a section `after:` a shipped id, reorder, hide |

When Seikika improves the first three, the operator's arrangement still applies, because it names
sections by id. Section ids are therefore part of the contract (§2.2). The own sections:

| Kind | Own question |
|---|---|
| Portal | What does it hold? A row of counts and links to its overview, manifest and source; never the overview itself |
| Scorecard | How do the entities it rates do? |
| Rule | Which entities fail it? |
| Kind | What's in it? A compact roster, weakest first, linking to the list page |
| Field | What values does it take? |
| PortalConnector | What does it bring in? |
| Rubric | What does it ask, and how do assessments go? |
| Track | What does it hold? |
| Campaign | How far along is it? |
| Assessment | What did it find? |
| Action | What does it do, and to what? |
| User | What do they belong to and own? |
| Group | What does it own, and how is it doing? |
| Language | How much is written in it, and what checks it? |
| Unit | What is in it, and what is it written in? |

These questions are kept with each kind, in the `docs` of its entry in `kinds.yaml` (§5.1).

### 5.1 One source for what readers are told

Each entry in `crates/seikika-model/reserved/kinds.yaml` has a `docs` map beside its description:
the shape of its ids, the question above, and where its entities come from. Loading takes `docs` out
before a manifest gets the kinds, so rewording it changes no manifest, policy digest or approval.

| Reader | Gets it from |
|---|---|
| [Reserved kinds](../../npm/site/src/content/docs/reference/reserved-kinds.mdx) on the docs site | `seikika describe reserved-kinds`, when the site is built |
| **Built into every portal** on a kind's list and in the schema map | `kinds.<Kind>.docs` in the report |
| A page's own section | `page::own_question` |

`reserved.undescribed` fails the core's tests when a kind lacks any part of it. The table of
questions above and the one in §2.1 record the design. `kinds.yaml` wins where they differ.

## 6. Building it

Each step ends with the check pyramid green (`cargo test`, clippy, `validate`, the reference
portal's oracle and S4S's ratchet) and is pushed to the long-running branch.

1. **Reserved declarations in the core.** The thirteen kinds of the first decision (fifteen since `Language` and `Unit`) are YAML compiled into
   `seikika-model` and added at load; `validate` reports the `reserved.*` codes; `ModelPart` reads
   the declarations. *Exit:* a portal without `meta-scoring` has the model kinds, and one that
   redeclares `Scorecard` fails `validate`.
2. **The core feeds them.** The report, serve and test pipelines describe the portal in process.
   `meta-scoring` loses its kind declarations and connectors. *Exit:* S4S reports the same entities
   and levels as before, apart from moved field paths.
3. **The split.** Signals move to `meta.*`; `seikika-meta-signals` ships. *Exit:* S4S's ratchet
   passes after `--update` with no scorecard level lost.
4. **Group and User.** Bindings, the Group structure, core tuples; the six portals migrate.
   *Exit:* the reference portal's FGA tests pass with no hand-written membership emits.
5. **Action.** Entities from `actions`. *Exit:* `seikika get action:acme/install-approved-app`.
6. **Pages.** The `model` spec, the own sections and the arrangement key. *Exit:* every reserved
   kind's page renders through the engine, and the old dedicated routes redirect to it.

## 7. What is built

All six steps are built. The arrangement
key of step 6 is the existing tier 2 `page` key: an operator's entry names a section of `model` by
id, as it did on `guide`.

| Piece | Where | Notes |
|---|---|---|
| The ten model kinds' declarations, and `Group` and `User` | `crates/seikika-model/reserved/kinds.yaml`, loaded by `seikika_model::reserved` | Appended after the portal's own kinds, so a portal's pointers are unchanged; diagnostics on them name `seikika:reserved/kinds.yaml` |
| Bindings | `reserved::inject` | A `Group` or `User` entry without `fields` keeps its identityFrom, sources and map and takes the core's fields in place; the core's copy is then not appended. Unbound, they take native values only |
| Core tuples | `reserved/authz.rs` | Appended to `authz.tuples` as ordinary CEL derivations, so `derive`, `validate` and `plan` treat them like a portal's own. Each is added only when the model file has the type and direct type it writes. The reference portal's oracle implements them separately in Python |
| CODEOWNERS by `externalIds` | `seikika-derive` `authority()` | `teamField` is gone: `@acme/payments` matches the Group with `github:acme/payments` or `gitlab:acme/payments` |
| `ref` fields are edges in the report | `seikika-api` `report.rs` | The API's graph already read them so; now the report's entity relations do too, so `Group.parent` keeps the GitLab subgroup chain in `nested-monorepo` |
| The `seikika` and `seikika-assessments` connectors | `reserved::inject` | `seikika describe portal` on the portal, the paths in `portal.describes`, and `--results` when the portal keeps `results.json`; assessments from `assessments/` and `portal.assessmentDirectories`. `seikika assess submit` pushes to `seikika-assessments` by default |
| `reserved.redeclared`, `reserved.unknown`, `reserved.bound` | `validate.rs` | A binding of a core-fed kind, or a second binding of `Group` or `User`, is `reserved.bound`; a reserved name with fields of the portal's own is `reserved.redeclared`. `reserved.deprecated` waits for the first deprecated field |
| Extensions add relations | `extend.rs`, `extension.relation` on a clash | How S4S links assessments to its own kinds, and how `meta-scoring` links its reviews |
| Namespaced scope fields | `scopeField: meta.inReview` | Rubrics, briefs and preflight read the namespace's object |
| `ModelPart` from declarations | `model_kinds.rs` | A kind is part of the model when the core declared it, whatever feeds it |
| `Action` entities | `seikika describe portal`'s `action` records, mapped by `kinds.yaml` | Id `action:<portal>/<name>`, the one the UI already used; `actsOn` → the target `Kind`. `verified` is true when the action has a postcondition it does not mark unverified |
| The `model` template and own questions | `crates/seikika-model/pages/model.yaml`; `page::default_template`, `page::own_question` | A reserved kind with no `display.template` resolves to `model`; the report writes the resolved page for every reserved kind |
| The `own` block | `npm/report-ui/src/entity-page/blocks/OwnBlock.vue`, `entity-page/own/own.ts` | Scorecards, rules, tracks, campaigns, rubrics and assessments show their dedicated view's body under the page's heading; `Kind`, `Field`, `Portal`, `PortalConnector`, `Action`, `Group` and `User` are drawn from the report |
| One address per model entity | `lib/routes.ts` `onModelPage` | Where the report gives a kind the `model` page, `#scorecard/x`, `#rule/…`, `#track/…`, `#campaign/…`, `#rubric/…` and `#assessment/…` redirect to `#entity/<id>`. A report without it keeps the dedicated views. `#compare/…` and `#action/…` stay: one compares snapshots, the other previews and runs |
| `meta-scoring` as opinions | `packages/meta-scoring/fragments/signals.yaml` | 28 signal fields under `meta.*`; its own `reviewsScorecard`, `reviewsRubric` and `reviewsPortal` relations on `Assessment` keep its review fields to its own rubrics. Parameters `root`, `describeCommand`, `manifest`, `assessments` and the four relation pairs are gone; `portal` is new |
| `seikika-meta-signals` | `crates/seikika-meta-signals` | The tool: `seikika-meta-signals PORTAL [--results FILE]` prints `scorecard`, `rubric` and `portal` records with the text heuristics, the criteria every assessment passes, the meta rule that gates each fact and the meta cards' committed levels. The code moved out of `seikika describe portal`, which no longer reports them. Released, installed and staged in the image beside the runner |
| The `meta-signals` connector | `signals.yaml` | `builtin:runner` runs the tool on the package's `portal` parameter; the three signal maps read it instead of the core's `seikika` connector |
| First-party tools beside the runner | `seikika-connector-runner` | A job whose program is `seikika` or a bare `seikika-*` name runs the binary next to the runner when there is one, as `seikika` already did |
| `Language` and `Unit` | `kinds.yaml`; `reserved::inject` adds the `seikika-languages` connector when the manifest has `languages`; `crates/seikika-languages` | A `builtin:runner` job of `seikika resolve --records`. The own block shows a language's share, profile and ungoverned files, and a unit's subject and languages. tokei's counts are the `languages` package's `tokei.*` extension ([file-resolution.md](file-resolution.md)) |
| Discovery leaves mapped `portal` records alone | `federation.rs` `expand_discovered` | A connector whose `portal` records a kind or extension already maps is not treated as a child-portal inventory |

Differences from the decisions, found while building:

| Decided | Built | Why |
|---|---|---|
| 174 of the 202 fields become core facts | 170 core facts: 159 from the package's non-`Waiver` kinds plus 11 federation fields on `Portal` | The count in [D01M91JBZYCJTWTDF6KFTVT5YPK](../decisions/D01M91JBZYCJTWTDF6KFTVT5YPK.md) included `Waiver`'s fields |
| `Waiver` keeps a connector of its own | `Waiver` maps the core `seikika` connector's `waiver` records | A second describer would run `describe portal` twice for one record type |
| `Scorecard.meta`, a core fact | Renamed `ratesModel` | `meta` is `meta-scoring`'s namespace |
| No portal binds a core-fed kind | Any connector that sends `portal` records feeds `Portal` | Federation already worked this way for `federation.children`; a workspace that discovers child portals, or a remote inventory, does the same without a declaration |
| Reserved kinds are scored like the portal's | `describe portal` leaves out reserved kinds, their core fields and the core connectors; it keeps the fields extensions add | The core's declarations are the same in every portal, so S4S and the two examples it describes counted them three times. `kinds.yaml` itself is held to the decisions by guards instead ([assessment-trust.md](assessment-trust.md) §2): `reserved::contract` checks the decided list, types and descriptions, and the released shape (`reserved/released.json`, `reserved.removed`, `reserved.retyped`), and `validate` warns about reads of deprecated fields (`reserved.deprecated`) |

More differences, from step 4:

| Decided | Built | Why |
|---|---|---|
| `User.memberOf` ← `Group.members` | Not a field | Members are logins, not ids, so no relation carries them; the User page (step 6) lists the groups whose `members` hold the login |
| `memberGroups` and the interaction lines → Group | Lists of group ids | A binding can't declare relations, and the core tuples read fields; `parent` is a `ref`, so it is an edge as well |
| Six portals migrate | Five, plus `seikika init`'s catalog, the TypeScript builder prototype and `experiments/backstage-compare` | `federated-storage` binds in its shared `catalog.yaml` |

More differences, from steps 5 and 6:

| Decided | Built | Why |
|---|---|---|
| `Action` declared like the model kinds | Declared, but not a `ModelPart` | Actions have their own list page and run route; nothing scores them as part of the model yet |
| Every reserved kind's page lists its own content | `Kind`, `Field` and `Portal` of a portal S4S `describes` say their entities are in that portal's report | The describer lists another portal's model, not its catalog, so a roster or value count here would be empty or wrong |
| The old dedicated routes redirect | All but `#compare/…` and `#action/…` | Comparison and running are views of their own, not the entity |

More differences, from step 3:

| Decided | Built | Why |
|---|---|---|
| The tool reads a portal directory | It reads a directory or a manifest file, the portals in its `portal.describes`, and the directory's `results.json` unless `--results` names another | The core's describer took those paths from `reserved::inject`; a tool run by hand finds them itself |
| The package runs the tool on its portal | Through a `portal` parameter, which defaults to `${seikika:portal}`, the including portal's path from where Seikika runs | A package names the portal that includes it with that token ([packages.md](packages.md)); set `portal` to describe another one |
| Any connector that sends `portal` records feeds `Portal` (step 2) | Except one whose `portal` records the manifest maps itself | Otherwise the signals connector became a child-portal inventory: its records took the child map, which needs `key`, and it joined `Portal`'s `identityFrom` |
| Installers fetch every first-party binary | `install-release.sh` and `actions/report/install.sh` skip `seikika-meta-signals` when a release has no archive for it; the published-binary check in `mise.yml` does not list it | Releases before this one don't have it |

S4S after step 3: no ratchet regression. All 1185 `meta.*` values on 410 entities equal the report
from before the split; the new crate and `connector:seikika/meta-signals` enter at gold.

S4S after step 2: no ratchet regression. 187 core fields, 10 kinds and 2 connectors are no longer
S4S's entities; the 28 signal fields are new under `meta.*`, at gold. After step 4, the reference
portal's `Group` and `User` and their six fields leave S4S the same way, again with no regression.
The reference portal's FGA tests pass (3 tests, 16 checks) with only its static tuples and its
Repository emit written by hand. After steps 5 and 6, S4S's ratchet again shows no regression, and
`seikika get action:acme/install-approved-app` on the served reference portal returns the entity
from `connector:seikika`.

## Sources

- The round 8 board of page mocks, and rounds 1–7 before it ([research log](../research-log/2026-12-04-reserved-kinds.md)).
- `examples/enterprise-federation/orgs/*.yaml` and `crates/seikika-org/src/scenario.rs`
  (`Team`, `Interaction`) for the org structures.
- `examples/reference-portal/seikika.yaml` and `authz/model.fga` for the membership and owner
  tuples portals write today.
- [Team Topologies](https://teamtopologies.com/key-concepts) (secondary) for the interaction modes.
