# Enterprise federation: one kind, many owners

*Status: built (D01M8W1HS7H5R80QYAAWY2MXASE). This document is about the box: how Seikika carries
many owners' standards on one catalog and composes many portals into one view. It works on the
top-down end of the current focus (D01M80Y0XEK069GD08VCCNF0WB8), in the operator SDLC: operators
of platform, division and parent portals declare packages, terms and components, and Seikika
validates the composition. The maintainer SDLC owns the scenario harness and its CI checks.*

## 1. Conclusion

**Give every kind one owner and every field one owner, and decide what a word means where two
catalogs meet.** The rest of federation follows from that:

| Organization need | Seikika capability | Where it is checked |
|---|---|---|
| A platform team, a design system team and an observability team each add standards to `Service` | `kindExtensions`: fields under a namespace the team owns (`entity.ci.minutes`) | `seikika validate` |
| A horizontal team sees its standard across every repository, and nothing else | An ordinary portal that includes the catalog package and its own package, scoped by its connectors | Each portal's own report |
| A division, a startup or a monorepo team uses a word that means something else elsewhere | `federation.terms` with `meaning: distinct`, kept apart and labelled by source | `seikika validate --tree` |
| The CTO's office wants one list of services across a startup that calls them workloads | `meaning: shared` with `aliases: {startup: Workload}` | `seikika validate --tree` |
| Prevent an accidental merge | Collisions are warnings, or errors with `strictTerms`, and near-miss spellings are flagged | `seikika validate --tree` |
| Prevent one team overwriting another's data in the merged view | `namespace.clash`, `term.incompatible` | `seikika validate --tree` |
| Let two teams evolve independently | Additive changes merge across versions (`namespace.skew` is a note), and type changes are `namespace.breaking` errors | `seikika validate --tree` |

Sixteen organization structures test it, from Team Topologies and Spotify squads to matrices,
three lines of assurance, holding companies and an acquisition (§5). Each runs in milliseconds in
`cargo test`. Nine scenario roots also run through the CLI with GitLab-style fixtures, and all
sixteen run in the browser in the [federation playground](https://seikika.com/federation/playground/).

## 2. Words: shared, distinct, inherited, collision

Within one portal, kind names are unique, and a second declaration is an error that now names both
owners. Across portals the same word is normal, and only its owners know what it means. Seikika
never guesses. The parent portal where two catalogs meet declares it.

| Meaning in a view | When | Effect |
|---|---|---|
| `unique` | One portal uses the word | Nothing to decide |
| `inherited` | One owner, or one identical unowned definition, in several portals (a package included twice) | Merged, no declaration needed |
| `shared` | `terms.<Kind>.meaning: shared` | Merged: entities with one ID become one row, and each source's fields and scores are attributed |
| `distinct` | `terms.<Kind>.meaning: distinct` | Kept apart as `Kind@source` |
| `collision` | Two owners, no declaration | Kept apart, reported as `term.collision` (a warning, or an error under `strictTerms`) |

- **Aliases** let a source keep its own name: `aliases: {kumo: Workload}` merges the startup's
  `Workload` into `Service` without a rename.
- **Decisions travel up.** A team that owns a monorepo declares its words in its own portal, and
  every ancestor honours that unless it declares the word itself. This mirrors how bounded
  contexts are mapped at their boundary, not centrally ([Fowler, Bounded Context](https://martinfowler.com/bliki/BoundedContext.html)).
- **Near-misses** (`Component` and `Components`, case or separators) are flagged until each
  spelling is decided.
- **A merged word must merge safely.** A base field with two types (`term.incompatible`), a
  namespace with two owners (`namespace.clash`) and a published field that changed type between
  the versions in use (`namespace.breaking`) are errors. Each message names both owners.

Undecided words stay apart rather than merging, because a wrong merge is silent. A wrong split is
visible as two rows and a warning.

## 3. Kinds: one owner, extended by namespace

```yaml
kindExtensions:
  - kind: Service
    namespace: ci
    owner: group:ci-platform
    fields: {signed: {type: boolean}, minutes: {type: integer}}
    map:
      - {from: gitlab-ci/pipeline, id: "'service:' + record.project", set: "{'signed': record.signed, 'minutes': record.minutes}"}
```

| Rule | Why |
|---|---|
| Extension fields fold into the kind as `ci.signed`, and derive nests them, so CEL reads `entity.ci.signed` | One kind, one entity, one URL. Scorecards, reports, API and MCP need no new concept |
| Every entity carries each namespace as an object, empty without data | `has(entity.ci.minutes)` is safe on any entity |
| Extension map rules decorate and never create | A horizontal team can't add entities to a catalog it doesn't own. The kind's `identityFrom` decides |
| One namespace has one owner. The same owner may extend it from several files | Two teams can both have `coverage` (`ci.coverage`, `qa.coverage`). Two owners of `ci` would overwrite each other |
| A namespace may not shadow a base field, and `extensible: false` closes a kind | A complicated-subsystem team or a compliance function can keep its register closed |

The fold happens when the typed manifest is deserialized (`seikika_model::extend`), so validate,
derive, reports, the API and MCP all see the folded kind. Field provenance keeps the full name
(`ci.minutes`), and publications carry it with the namespace. Fields record their `namespace`
and `owner`, so any reader can show who owns each part of a kind.

**Rejected alternatives.**
- *Owner-qualified kind names everywhere* (`ci/Service`): every scorecard and query would name a
  team, and a reorganisation would rename the catalog.
- *Merging fields by name across teams*: GraphQL federation calls the result a value conflict and
  resolves it with field ownership ([Apollo entities](https://www.apollographql.com/docs/graphos/schema-design/federated-schemas/entities/intro)).
  Namespaces are that ownership.
- *Separate kinds per team joined by relations*: possible today, but it turns one service into
  four rows, and every roll-up needs a join.

## 4. Evolving independently

A team publishes its extension as a package version, and portals upgrade on their own schedule.
In the parent's view, the namespace merges across versions:

- **Additive change** (a new field) is safe. The view shows it where present, and
  `namespace.skew` lists the sources still on the earlier version: a rollout burn-down.
- **A type change to a published field** breaks every scorecard that compares it, so it is
  `namespace.breaking`, caught at the fleet level before adoption. The remedy is the same as for
  a schema registry's compatibility check: add a field rather than change one
  ([Confluent compatibility types](https://docs.confluent.io/platform/current/schema-registry/fundamentals/schema-evolution.html)).
- **A scorecard keeps its name across versions**, and each source keeps its own version's result.
  Graduating a rule from one owner's package to another's is a change of home. A portal that still
  includes the old copy beside the new one gets a duplicate-scorecard error that names both
  owners.

## 5. The organization scenario harness

Org designs should be cheap to add and fast to check. The harness is the `seikika-org` crate,
which has no IO, no clock and no network, so it also compiles to WebAssembly.

**A scenario** (`examples/enterprise-federation/orgs/<name>.yaml`) holds a `recognize` sentence
and `grouping` tags for the gallery, the teams (with Team Topologies types and interaction modes), the packages each team owns (ordinary manifest
fragments), the portals (owner, parent, includes, terms, scope), a shared *world* of connector
records, and CEL assertions over the result. The harness fills in what every portal would repeat,
such as `apiVersion`, the `portal` block and owners, and builds each manifest with the same
`include` merge as the loader.

**Each run** validates every portal with `validate_manifest`, derives it with `FullRecompute`,
composes each parent's view (vocabulary, merged catalog, scores by source) and evaluates the
assertions. `cargo test -p seikika-org` checks every scenario. Each must pass its assertions,
match its reviewed summary in `expected/`, and name every invalid portal in some assertion, so a
portal can't be broken by accident. Sixteen scenarios run in under a second.

**Misconfigurations.** An internal corpus of single-fault failing cases, kept beside the model
and harness tests and not published, pins each diagnostic exactly, and a guard requires one for
every code the federation features emit (D01M8WMM84JYSMHZQ63SSXBKJ2D).

**N full-stack squads.** Each scenario names its full-stack squad in `squads`: a stream-aligned
team that owns at least two layers (a web front end and an API, say). With `squads.count: N` the
harness copies that squad N − 1 times, renaming everything its `token` names (the team, the
portals it runs and their scopes, and the world records that mention it: `checkout` becomes
`sq2-checkout`). Above one squad, the scenario's own assertions give way to invariants that hold for
any N: every copy validates and scores exactly like the template, no existing score moves, no new
vocabulary finding appears, and every federated view grows by exactly one squad per squad.
`cargo test -p seikika-org` runs all sixteen structures with 2, 8, 32 and 64 squads; 64 squads
(up to 133 portals) takes at most 2.4 seconds in a debug build. A token that also names another
team's things fails the invariants, which a test pins. The scaling test found that an extension's
map rule reading the same connector as the kind's identity source still created entities; derive
now establishes identity only from the kind's own rules.

**Full stack.** `seikika_org::export` writes a scenario root as a real checkout: component
portals, package directories included by path, and record fixtures shaped like the GitLab
connector's. `crates/seikika-cli/tests/org_full_stack.rs` runs `seikika validate --tree` and
`seikika report --tree --fixtures` on nine roots and requires every portal's scores and the root's
vocabulary findings to equal the harness's. The two paths can't drift.

| Scenario | Structure | Federation capabilities |
|---|---|---|
| `acquisition` | CI/CD and design-system platform teams, a division, an acquired startup, the CTO's office | Kind extensions, horizontal portals, shared term with alias, roll-up |
| `team-topologies` | Stream-aligned, platform, enabling, complicated-subsystem | Inherited terms, pilots, closed kinds |
| `functional` | Five craft departments | Five namespaces on one kind |
| `divisional` | Consumer and business divisions | Shared and distinct terms, a collision warning |
| `matrix` | Craft × product line | Diamond includes, duplicate scorecard owners, version fix |
| `spotify` | Squads, tribes, chapters, a voluntary guild | Grassroots horizontal portal, chapter namespaces |
| `deep-hierarchy` | Six levels, one without a portal | Decisions travel up, term aliases |
| `monorepo-components` | Platform catalog vs a UI kit inside a monorepo | Distinct terms, strict vocabulary, near-misses |
| `namespace-clash` | A startup sub-team's `ci` namespace | Clash caught in the view and in one portal, a rename fixes it |
| `version-skew` | Teams on ci 1.4 and 2.0, a 3.0 draft | Skew notes, breaking change previewed |
| `holacracy` | Nested circles with governance records | Strict terms, circle-owned standards |
| `inner-source` | A rule moving team → org → company | Graduation, duplicate homes |
| `holding-company` | Three independent brands | A thin parent, comparison of three standards |
| `three-lines` | First line, risk and compliance, internal audit | Closed control register, audit independence |
| `geographic` | Regional privacy offices on global services | Three regional namespaces |
| `open-source-foundation` | A TOC and independent projects | Maturity across projects, distinct releases |

Scenarios describe structures from the organization design literature (§8) without prescribing
one. Each says what Seikika does for that shape, and its assertions are the claim's evidence.

## 6. The playground

The [federation gallery](https://seikika.com/federation/) is built for a leader looking for their
own organization: a search box, filters by how the organization groups its people ("Matrix: craft
× product", "Regulated, with risk and audit"), and a card per scenario with a build-time org chart
coloured by team type, the sentence that says who will recognize it, and the teams its standards
come from. The catalog test rejects a scenario without a `recognize` sentence or with an unknown
grouping, so every new structure lands in the gallery findable. Each scenario's page renders its
organization chart, portal tree, kinds by owner, vocabulary, scores and tests. The
[playground](https://seikika.com/federation/playground/) is a YAML editor beside the same views,
re-evaluated as you type. Its **Full-stack squads** control rewrites `squads.count`, so the same
structure can be explored with one squad or five hundred. It follows the [OpenFGA playground](https://play.fga.dev/)'s model:
tangible, tested examples, and the real engine rather than a mock-up.

The engine is `seikika-org-wasm`: the harness compiled to `wasm32-unknown-unknown`, 6 MB (1.5 MB
gzipped), with a four-function ABI and one import for random bytes. It needs no wasm-bindgen
glue. To make it build, `seikika-store` keeps Postgres behind a default `postgres` feature, derive
reads the clock only for timings, and getrandom uses its documented `custom` backend for this
target (`.cargo/config.toml`). The site's build evaluates every scenario with this module, so the
static pages show what the playground computes. Its output is identical to the native harness on
all sixteen scenarios.

## 7. Limits and next steps

- **Composition is a view.** Merged catalogs and findings are computed in the harness and in
  `validate --tree`. The hosted report still shows each child's publication under its source,
  with catalog aliases. Rendering the merged view in the report UI is next.
- **Vocabulary is by kind name and field type.** Identity sources and enum values are not
  compared yet. A shared word whose sources key entities differently merges only through catalog
  aliases.
- **Relations in extensions are not supported**, because `inbound.<name>` has no namespace
  syntax.
- **Scenario `scope` is a stand-in for connector configuration.** The export writes the scoped
  records as fixtures, so the CLI sees the same input.
- **Campaigns read the clock**, which wasm32 lacks, so scenarios don't use campaigns yet.

## 8. Sources

- Skelton & Pais, *Team Topologies* (2019). Primary concepts at [teamtopologies.com/key-concepts](https://teamtopologies.com/key-concepts). Martin Fowler's [summary](https://martinfowler.com/bliki/TeamTopologies.html) is secondary and notes that the four types are a simplification.
- Kniberg & Ivarsson, [*Scaling Agile @ Spotify*](https://www.jfokus.se/jfokus13/preso/jf13_ScalingAgile.pdf) (2012). The authors call it a snapshot, not a framework.
- The IIA, [Three Lines Model](https://www.theiia.org/globalassets/documents/resources/the-iias-three-lines-model-an-update-of-the-three-lines-of-defense-july-2020/three-lines-model-updated-english.pdf) (2020).
- [Holacracy Constitution v4.1](https://www.holacracy.org/constitution/4-1/): circles, lead link and rep link.
- Conway, [How Do Committees Invent?](https://www.melconway.com/Home/Conways_Law.html) (1968).
- Mintzberg, *Structure in Fives* (1983), and Galbraith, *Designing Organizations*: functional, divisional, matrix, geographic and front-back forms. Book references, used for the vocabulary of forms and not quoted.
- Davis & Lawrence, [Problems of Matrix Organizations](https://hbr.org/1978/05/problems-of-matrix-organizations) (HBR, 1978).
- Goold & Campbell, *Strategies and Styles* (1987): parenting styles in diversified groups. Book reference.
- [InnerSource Commons patterns](https://patterns.innersourcecommons.org/) and the [CNCF TOC process](https://github.com/cncf/toc/blob/main/process/README.md).
- [Apollo Federation entities](https://www.apollographql.com/docs/graphos/schema-design/federated-schemas/entities/intro), [Backstage entity references](https://backstage.io/docs/features/software-catalog/references/), [Fowler, Bounded Context](https://martinfowler.com/bliki/BoundedContext.html), and [Confluent schema compatibility](https://docs.confluent.io/platform/current/schema-registry/fundamentals/schema-evolution.html).
- Seikika: [federation](federation.md), [federation inventory](federation-inventory.md), [component portals](component-portals.md), [packages](packages.md).
