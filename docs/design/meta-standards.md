# The Default Meta-Standards: One Table, Shipped With Every Portal

*Status: **changed by [reserved-kinds.md](./reserved-kinds.md)** (D01M91JBZYCJTWTDF6KFTVT5YPK): the kinds this package scored move into the core; the package keeps its scorecards, rubrics and signals under `meta.*`, and is recommended, not required. Before that: partly built, 2026-12-03 (D01M8XJEK8YFTC5R51AKQA6P33X, D01M8Y571ZWW2ETYM027VJ8N5AX): §3's rows marked **Built** are in
`packages/meta-scoring` and run on this repository; rows marked **New** are proposed. About the box ([seikika-and-tools.md](./seikika-and-tools.md),
D01M7ZRAJT47W11X5X3FEJ6QTX8): how the box judges the standards it carries. Layers: **package author**
(the meta-standards are a package) and **operator** (every operator gets them on `seikika init`).
Builds on [scorecards-for-scorecards.md](./scorecards-for-scorecards.md) (D71, D79, D80),
[meta-standards-review.md](./meta-standards-review.md) (D01M831P5QWJQ4A2FT85N5MXJQF) and
[campaigns.md](./campaigns.md) (D01M7Y11G0YZT23W26Z9D3XW68Y).*

---

## 1. Conclusion

The project charter gives this work three tests. A standard should be auditable against observable
evidence. The author should give adopters an easy way to comply, with enforcement where the operator
chooses a reliable gate. The standard should be easy to author, adopt and share with its rationale,
examples and checks. Prefer a deterministic test when it can answer the question. Use a rubric with
observable criteria when the answer requires judgment. [Project charter](../../npm/site/src/content/docs/philosophy/index.md)

Apply those tests to this table too. Authors should be able to maintain a meta-standard's prose and
its links to evidence and executable checks once, and deliver them through the same package, human
reference and agent guidance. [Standards publishing proposal](./standards-publishing.md)

**A meta-standard is a standard for writing standards.** This document lists them in one table (§3),
one row per statement. Each row names the subject it judges, the cheapest reliable way to check it,
and whether Seikika already checks it. They ship as one package, `meta-scoring`, which
`seikika init` includes by default (§4).

**Judgement is spent on rubrics, not on assessments (D01M8XJEK8YFTC5R51AKQA6P33X).** The package no
longer reviews each assessment (`assessment-quality`, `review-assessment`). A rubric for rubrics,
`rubric-quality`, judges every rubric once, itself included (§3.8.1). This is the same move as
judging a kind rather than each of its fields: the rubric decides what every assessment under it
asks, so judging it covers them all at once. The recursion stops after one step, because an
assessment of a rubric is keyed to the rubric's definition, and writing it changes no definition
(§3.13).

**Judgement sits at the root, checks at the leaves (D01M8Y571ZWW2ETYM027VJ8N5AX).** Rules are judged
as parts of their scorecard, a deterministic grader flags rubric criteria a rule could decide, and
one root rubric, `portal-quality`, asks whether the portal's meta-standards are good over a rollup of
the whole graph ([standards-graph.md](./standards-graph.md)).

**Most of the table was already built.** `packages/meta-scoring` scores rules, scorecards, kinds,
fields, connectors, rubrics and assessments. Four gaps stop it from being the out-of-the-box set the
operator needs:

| Gap | Today | Proposed |
|---|---|---|
| **Not out of the box** | An operator has to know the package exists and vendor it. `seikika init` doesn't offer it | `init` includes it, with a `portal-quality` track and a draft campaign (§4.3) |
| **Subjects with no meta-standard** | Tracks, campaigns, waivers and the portal as a whole aren't scored | **Built:** `meta-track`, `meta-campaign`. Proposed: `meta-waiver`, `meta-portal` (§3) |
| **Signals that need live data** | Meta rules read only the manifest, tests and fixtures. Dead kinds, empty fields, saturated levels, overdue campaigns and expensive rubrics aren't visible | `health-*` scorecards: observed, advisory, never in the ratchet (§2.2). **Built:** `health-campaign`. Proposed: the rest |
| **Rubric cost** | Nothing estimates what a rubric costs to keep fresh | **Built:** `meta-rubric/within-budget`, verdicts per full refresh (committed assessments × criteria) against `verdictBudget`. Proposed: the token estimate (§3.8) |

**What meta gold means doesn't change.** Gold on a meta-standard means *well-formed*, not *good*
([meta-standards-review.md](./meta-standards-review.md) §1). The new rows keep that line: form is
checked and gated, live health is reported, and quality is judged by reviewers.

**Corrections to the starting sketch:**
- **Naming case is already enforced.** The manifest schema requires `PascalCase` kinds,
  `lowerCamelCase` fields and `kebab-case` names for everything else. Snake case can't be written.
  What remains is *vocabulary*: one word for one concept across kinds (§3.2).
- **There is no field limit to stay under.** Seikika's schema has no cap, and Port documents
  blueprints as taking any number of properties. A field budget is about a readable catalog, so it
  is a chosen, adjustable number, not a platform limit.
- **"Prefer deterministic rules over rubrics" belongs to rules and rubrics, not tracks.** A track has
  no rules; it states the *why* that its scorecards measure.

## 2. How a meta-standard is written

### 2.1 The parts of each row

Each row of §3 has:

| Part | Meaning |
|---|---|
| **Id** | Stable reference, such as `F3` (Field, third row) |
| **Statement** | One requirement. **MUST** gates; **SHOULD** advises (RFC 2119 and RFC 8174 usage, as in ISO/IEC Directives Part 2's *shall*/*should*) |
| **Why** | The lesson or source it comes from (GQM: no metric without a goal and a question) |
| **Check** | The cheapest reliable mechanism (§2.2) |
| **Codified as** | The Seikika object that holds it: a validate error, `scorecard/rule` at a level, or a rubric criterion |
| **Status** | **Built** (in `meta-scoring` or `seikika validate` today) or **New** |

Thresholds follow [thresholds.md](./thresholds.md): each number is **measured** on our repositories
or **chosen** and labelled. Every chosen number here is a package parameter (`with:`), so an operator
can change it without forking the standard.

### 2.2 Four ways to check, cheapest first

| Check | What it reads | Deterministic | In the ratchet | Cost | Use when |
|---|---|---|---|---|---|
| **Validate** | The manifest | Yes | Fails the build | Free | Breaking it makes the portal wrong, not just worse (a dangling reference, an empty level) |
| **Meta rule** (`meta-*`) | Manifest, CEL analysis, tests, fixtures (`seikika describe portal`) | Yes | Yes, with `newEntitiesAtLeast: bronze` | Free | A property of the definition's form |
| **Health rule** (`health-*`) | Live results and history (`describe portal --results`) | No | No: `ratchet.advisory` | Free | A property that only shows on real data: cardinality, fill rate, saturation, staleness |
| **Review criterion** (`review-*` via a rubric) | An agent's assessment | No | No: advisory (D79) | Tokens | Whether the definition is *good*: measures its intent, can't be gamed |

The order is the meta-standard on meta-standards: **don't judge with a rubric what a rule can decide,
and don't gate on what live data or a model decides.** Health rules are new. They keep D71's promise
that live outcomes never feed the ratchet, while making them visible instead of discarding them.

### 2.3 What industry practice says, and what we take

| Source | Practice | Taken as |
|---|---|---|
| Goodhart, Campbell; [meta-standards-review.md](./meta-standards-review.md) | A measure that becomes a target stops measuring | Gate only on form; never call meta gold "good" |
| Basili et al., GQM (1994) | Goal, then question, then metric | **Track first** (T3); every rule and scorecard explains why (R2, S4) |
| ISO/IEC Directives Part 2; RFC 2119 | A requirement uses one verbal form and is verifiable | MUST and SHOULD in every row; a row without a check is guidance, and says so |
| Gawande, *The Checklist Manifesto* | Short lists of killer items at a pause point | Few rules per level (S6); safety-critical rules in the floor (R9) |
| Port scorecards | Default levels Basic, Bronze, Silver, Gold; an entity passes every rule of a level and those below; reduce rules and filter entities to keep scorecards fast | One level vocabulary (P3); cumulative ladders (already how Seikika scores) |
| OpsLevel rubric | Levels set **globally** for every scorecard, Bronze is mission-critical, campaigns are time-bound and can become checks | One vocabulary per portal (P3); campaigns retire or graduate (C4) |
| Cortex scorecards | Scorecards are living documents; minimum requirements in the lowest level; initiatives add a deadline | Health rules surface stale and saturated levels (S8, S9); campaigns carry dates (C1) |
| Backstage system model | A small set of core kinds (Component, API, Resource, System, Domain, Group, User, Location, Template), each with an owner | A kind budget (P1); owned kinds (K5) |
| Google AIP-140 and AIP-192 | One case for field names; no prepositions; a public comment on every field | Case is validated; vocabulary and descriptions are scored (F2, F4) |
| DAMA data-quality dimensions | Completeness, consistency, validity of catalog data | Fill rate (F7), one vocabulary (P2), declared types (F1) |
| LLM-as-judge research (Zheng et al. 2023; Microsoft and NVIDIA evaluator guidance) | Binary or categorical criteria with anchors are applied more consistently than numeric scales; judges need calibration examples; self-review is biased | Binary questions (B3), worked examples (B4), independent review (A5) |
| Azure Policy exemptions | An exemption names an assignment, a reason and an expiry | Waivers cite a decision and expire (W1, W2) |

## 3. The meta-standards

Fourteen subjects. The portal as a whole comes first, because several of the starting sketch's
statements ("don't have too many kinds", "one naming convention") are about the set, not one item.

### 3.1 Portal (the model as a whole) — scorecard `meta-portal` and kind `Portal` (built in part), rubric `portal-quality` (built)

| Id | Statement | Why | Check | Codified as | Status |
|---|---|---|---|---|---|
| P1 | A portal SHOULD keep its own kinds within a budget (chosen default: 20, excluding meta kinds) | Each kind is a page, a filter and a model to learn; Backstage's core model has nine | Meta rule | `meta-portal/kinds-within-budget`, silver; `with: {kindBudget}` | New |
| P2 | One concept SHOULD have one field name across kinds (`owner`, not `owner` on one kind and `team` or `ownedBy` on another); acronyms are cased one way (`apiUrl` or `apiURL`, not both) | Consistency (DAMA); case is validated, vocabulary is not | Meta rule over a synonym list plus acronym casing | `meta-portal/one-vocabulary`, gold; `with: {synonyms}` | New |
| P3 | Every scorecard MUST use the portal's one level vocabulary, in one order (default `bronze`, `silver`, `gold`, with `none` below) | OpsLevel sets levels globally; a team reads "silver" the same way on every card | Meta rule | `meta-portal/one-level-vocabulary`, bronze | New |
| P4 | Every track, kind, scorecard, rubric and connector MUST have an owner | Problems route to who can fix them ([meta-catalog.md](./meta-catalog.md) §1) | Meta rule | `meta-portal/everything-owned`, bronze | New; rubrics and connectors need an `owner:` property |
| P5 | A portal MUST have at least one track and one scorecard | A portal that scores nothing gives nothing to act on | Meta rule | `meta-portal/has-standards`, bronze | New |
| P6 | Meta-standards SHOULD be included and at bronze | The portal holds itself to the bar it sets ([meta-catalog.md](./meta-catalog.md)) | Meta rule | `meta-portal/self-scored`, silver | New |
| P7 | A portal MUST score its scorecards and rules, and SHOULD score every family of node it has | A family nobody scores drifts unnoticed | Meta rule over the root rollup | `meta-portal/scores-standards`, bronze; `scores-every-part`, silver | Built |
| P8 | A rubric SHOULD NOT judge a node whose to-one parent is judged too | One chain paid for twice ([standards-graph.md](./standards-graph.md) §1) | Meta rule | `meta-portal/judges-each-chain-once`, silver | Built |
| P9 | Re-judging every assessed subject SHOULD fit one budget (default 1,000 verdicts) | The refresh nobody pays for goes stale | Meta rule | `meta-portal/within-budget`, gold; `with: {portalVerdictBudget}` | Built |
| P10 | The tracks SHOULD serve the portal's stated goals; judgement SHOULD sit as high as it can; the standards SHOULD be worth their cost; exceptions SHOULD have a way out | Only a reader of the whole can say | Review criteria, once at the root | `portal-quality/*` | Built |

### 3.2 Kind — scorecards `meta-kind` (built) and `health-kind` (new)

| Id | Statement | Why | Check | Codified as | Status |
|---|---|---|---|---|---|
| K1 | A kind MUST appear in fixtures and be tested | Every rule reads it | Meta rule | `meta-kind/in-fixtures`, `tested`, bronze | Built |
| K2 | A kind MUST have a description, and so MUST its fields | People and agents learn the model from it | Meta rule | `meta-kind/described` silver, `fields-described` gold | Built |
| K3 | A kind SHOULD have at least one live entity | A kind with none is dead weight in every menu ([meta-catalog.md](./meta-catalog.md) §1) | Health rule | `health-kind/populated`, bronze | New |
| K4 | A kind SHOULD have more than one live entity, or a waiver that says why one is right | One entity is usually a field or a config value modelled as a kind | Health rule | `health-kind/not-a-singleton`, silver | New |
| K5 | A kind SHOULD declare `identityFrom`, and in a federation an owner | Ownership of the meaning; stable identity across sources and portals. Measured: none of the 45 kinds in the three described portals declares `owner:`, so an owner rule would fail everywhere and inform no one; it waits for federated portals | Meta rule | `meta-kind/identified` silver | New |
| K6 | A kind SHOULD keep its non-computed fields within a budget (chosen default: 30) | Readability; the catalog page and the filter list grow with it | Meta rule | `meta-kind/fields-within-budget`, silver; `with: {fieldBudget}` | Built |
| K7 | In a federation, a kind MUST have one owning portal; other teams add fields with `kindExtensions` under their own namespace and don't redefine the kind | One owner of meaning (D01M8W1HS7H5R80QYAAWY2MXASE); [federation.md](./federation.md) | Validate (namespace clash) and meta rule (redefinition in a child) | `meta-kind/single-definition`, bronze | Part built |
| K8 | Related kinds SHOULD be grouped in a `kindGroup` | Navigation once there are more than a handful | Meta rule | `meta-portal/kinds-grouped`, gold (when kinds > 7) | New |
| K9 | A kind's purpose SHOULD be clear from its description: what one entity is, and who acts on it | Judgement | Review criterion | `model-quality/kind-purpose` | New |

### 3.3 Field — scorecards `meta-field` (built) and `health-field` (new)

| Id | Statement | Why | Check | Codified as | Status |
|---|---|---|---|---|---|
| F1 | A field MUST declare its shape: a closed set is `enum` with `values`, a reference is `ref` with `to`, a list declares `items`; free `string` and `object` are for genuinely free data | Validity; types make filters, facets and CEL checks possible | Meta rule | `meta-field/has-shape`, gold | Built |
| F2 | A field MUST have a description that says more than its name (chosen: ≥ 4 words, not the humanized name) | AIP-192: every field documented | Meta rule | `meta-field/described`, silver (tightened) | Built; tighten |
| F3 | A field MUST have a value on at least one fixture | It is tested | Meta rule | `meta-field/populated-in-fixtures`, bronze | Built |
| F4 | A field name SHOULD be a noun phrase without prepositions (`errorReason`, not `reasonForError`), and a boolean SHOULD read as a predicate (`archived`, `hasRunbook`) | AIP-140 | Meta rule | `meta-field/well-named`, gold | New |
| F5 | A computed field MUST stay readable (≤ 60 CEL nodes, ≤ 1 loop) | Cheap and reviewable | Meta rule | `meta-field/computed-readable`, gold | Built |
| F6 | A closed-set field people filter by SHOULD be a facet | UI customization where it helps: one click instead of a query | Meta rule (`enum` without `facet` on a kind with a list view) | `meta-field/faceted`, gold | New |
| F7 | A field SHOULD be filled on most live entities (chosen: ≥ 20%), or be removed | A mostly empty field is clutter (DAMA completeness) | Health rule | `health-field/filled`, silver | New |
| F8 | A field that more than one source writes MUST declare its `authority` | Federation: who wins on conflict | Meta rule | `meta-field/authority-declared`, bronze | New |

### 3.4 Track — scorecard `meta-track` and kind `Track` (built)

| Id | Statement | Why | Check | Codified as | Status |
|---|---|---|---|---|---|
| T1 | A portal MUST have at least one track, and SHOULD keep them few (chosen: ≤ 7) | A track is a program; too many and none of them has focus | Meta rule | `meta-portal/has-standards` (P5); `meta-portal/tracks-within-budget`, silver | New |
| T2 | A track MUST have an owner and a description | Someone answers for the program | Validate (owner is required) and meta rule | `meta-track/described`, bronze | Built |
| T3 | A track MUST state the goal (the *why*) its scorecards measure, and link where it was decided | GQM: goal, question, metric | Meta rule | `meta-track/explains-why` (a link), silver | Built |
| T4 | A track MUST hold at least one scorecard, and every scorecard SHOULD belong to a track | No empty programs, no orphan standards. "Track first" is checkable as "no orphans" | Meta rule | `meta-track/has-scorecards` bronze; `meta-scorecard/in-track` silver | Built |
| T5 | A track SHOULD have at most a few open campaigns at once (chosen: 3) | Focus | Meta rule over campaigns that are neither drafts nor declared ended, so no date is read | `meta-track/focused`, gold; `with: {openCampaigns}` | Built |

### 3.5 Scorecard — scorecards `meta-scorecard` (built), `health-scorecard` (new), `review-scorecard` (built)

| Id | Statement | Why | Check | Codified as | Status |
|---|---|---|---|---|---|
| S1 | A scorecard MUST be tested and MUST have rules at every level | L4 ([scorecards-for-scorecards.md](./scorecards-for-scorecards.md) §2) | Meta rule | `meta-scorecard/tested`, `every-level-has-rules`, bronze | Built |
| S2 | Its fixtures MUST reach every level, and every rule MUST be tested | Every rung is exercised | Meta rule | `fixtures-show-the-ladder`, `every-rule-tested` silver; `fixtures-reach-every-level` gold | Built |
| S3 | A scorecard MUST be described | L2 | Meta rule | `meta-scorecard/described`, silver | Built |
| S4 | A scorecard MUST explain why it exists (`rationale:` and `links:`) | GQM (D01M868BY0KJNEYE9WBFZYEYFYH) | Meta rule | `meta-scorecard/explains-why`, silver | Built |
| S5 | A scorecard's title SHOULD be short (chosen: ≤ 32 characters) and name a concern ("Security", "Release readiness"), not an abstraction ("Best practices") | It has to fit a column header and a chip | Meta rule (length); review criterion (concern) | `meta-scorecard/concise-title` silver; `scorecard-quality/one-concern` | Built |
| S6 | A level SHOULD hold few rules (chosen: ≤ 7) | Checklists work when short | Meta rule | `meta-scorecard/short-levels`, gold | Built |
| S7 | Levels MUST form a ladder: a prerequisite below what depends on it, safety-critical rules at the floor | [thresholds.md](./thresholds.md) §1 | Review criterion | `scorecard-quality/levels-are-a-ladder` | Built |
| S8 | Every level SHOULD be reached by some live entity; a level nobody reaches SHOULD be collapsed or made a campaign | A level must be worth achieving on its own | Health rule (no entity at or above the level) | `health-scorecard/no-dead-level`, silver | New |
| S9 | A level SHOULD NOT be reached by every live entity, unless it is the floor | A saturated level decides nothing; graduate it into the floor or validate (Anthropic: graduate saturated evals into regression suites) | Health rule | `health-scorecard/no-saturated-level`, gold | New |
| S10 | A scorecard SHOULD have a clear, single concern and no obvious gap | Judgement | Review criteria | `scorecard-quality/one-concern`, `no-obvious-gap`, `actionable` | Built |

### 3.6 Rule — scorecards `meta-rule` (built), `health-rule` (new); judged as part of its scorecard

| Id | Statement | Why | Check | Codified as | Status |
|---|---|---|---|---|---|
| R1 | A rule MUST have a fix of at least five words, and SHOULD name where to act | L1 | Meta rule | `meta-rule/explains-fix` bronze; `fix-names-a-place` gold | Built |
| R2 | A rule MUST explain why (`rationale:`) | GQM | Meta rule | `meta-rule/explains-why`, bronze | Built |
| R3 | A rule MUST be tested and decided on fixtures; it SHOULD pass on one fixture and fail on another, and its tests SHOULD pin both | L4: tests and examples | Meta rule | `tested`, `decided-on-fixtures` bronze; `both-outcomes-on-fixtures` silver; `pins-both-outcomes` gold | Built |
| R4 | A rule MUST explain failures with evidence that names what failed | L2 | Meta rule | `always-explains` silver; `evidence-tracks-check` gold | Built |
| R5 | A rule MUST stay cheap and readable (≤ 30 CEL nodes, no nested loops) | L8 | Meta rule | `readable`, `no-nested-loops`, silver | Built |
| R6 | A rule SHOULD NOT fail on exactly the same fixture entities as another rule on the same scorecard | L11: non-redundant | Meta rule | `meta-rule/not-redundant`, gold | New |
| R7 | A rule SHOULD be decidable where it gates: not `unknown` on every live entity | L12: achievable in context (D70) | Health rule | `health-rule/decidable`, bronze | New |
| R8 | A rule that has passed on every live entity for a long time SHOULD become a validate check or be retired | It no longer ranks anything | Health rule | `health-rule/still-ranks`, gold | New |
| R9 | A safety-critical rule (a credential, a hidden instruction) MUST sit at the floor | Killer items; [thresholds.md](./thresholds.md) | Review criterion | `scorecard-quality/levels-justified` | Built (as part of its scorecard) |
| R10 | A rule MUST measure its intent, be hard to game, have a fix that leads to a pass and a justified threshold | L3, L9 | Review criteria, asked of each scorecard about its rules (D01M8Y571ZWW2ETYM027VJ8N5AX) | `scorecard-quality/rules-measure-intent`, `hard-to-game`, `fixes-lead-to-pass`, `levels-justified` | Built |

### 3.7 Campaign — scorecards `meta-campaign` and `health-campaign`, kind `Campaign` (built)

| Id | Statement | Why | Check | Codified as | Status |
|---|---|---|---|---|---|
| C1 | A campaign MUST have an owner, a track, an end date, a `targetPercent` and a description of the outcome | Specific, owned and time-bound (Cortex initiatives, OpsLevel campaigns) | Validate (owner and target) and meta rule | `meta-campaign/in-track`, `described`, `dated`, bronze | Built |
| C2 | A campaign SHOULD last a bounded time (chosen: ≤ 120 days) and SHOULD have a milestone when it lasts longer than 30 | Achievable; progress is visible before the deadline | Meta rule | `meta-campaign/bounded` silver; `has-milestone` gold | Built |
| C3 | A campaign MUST have a non-empty scope and SHOULD NOT start already met | A campaign that asks nothing is noise (`sinceStart`, [campaigns.md](./campaigns.md) §3.4) | Health rule | `health-campaign/asks-something`, bronze | New |
| C4 | Within a grace period after its end (chosen: 14 days), a campaign MUST be re-dated, removed (git keeps it), or closed with `status: ended` and its outcome; a met campaign's goal SHOULD graduate into a scorecard level | No zombie campaigns; OpsLevel: a campaign can become a check | Health rule (wall clock) | `health-campaign/closed-on-time`, bronze | Built |
| C5 | A campaign SHOULD be on pace: its percent no further behind a straight line from start to target than a chosen margin (25 points) | Early warning, not a surprise at the deadline | Health rule | `health-campaign/on-pace`, silver | New |

`closed-on-time` reads the wall clock, as campaign status already does, so it sits in the advisory
`health-campaign` card, not in the ratchet.

### 3.8 Rubric — scorecards `meta-rubric` and `review-rubric` (built), `health-rubric` (new)

| Id | Statement | Why | Check | Codified as | Status |
|---|---|---|---|---|---|
| B1 | A rubric MUST be described, in use, and guided on every criterion | — | Meta rule | `meta-rubric/described`, `in-use` bronze; `guided` silver | Built |
| B2 | A criterion SHOULD discriminate: not the same verdict on every assessment | A one-sided criterion measures nothing | Meta rule | `meta-rubric/discriminates`, gold | Built |
| B3 | A criterion MUST be one answerable question, answered pass, fail or unsure | Binary criteria are applied more consistently than scales | Meta rule: exactly one `?`, at the end (a form proxy; whether it asks one thing is judged by B9) | `meta-rubric/one-question`, silver | Built |
| B4 | A criterion SHOULD carry worked `examples`, at least one pass and one fail | Calibration for the judge | Meta rule | `meta-rubric/discriminates`, gold | Built |
| B5 | An assessment SHOULD go stale only when what its criteria read changes | Avoids re-assessment churn from unrelated edits | Review criterion: what the subject hash covers is a judgement, not a field | `rubric-quality/stable-subject` | Built |
| B6 | A rubric SHOULD have few criteria (chosen: ≤ 6) | Each criterion multiplies the cost | Meta rule | `meta-rubric/short`, silver; `with: {criteriaBudget}` | Built |
| B7 | A rubric's full refresh MUST stay within the portal's budget, or it MUST judge coarser subjects or sample | Rubrics are the only meta-standard that spends money | Meta rule, measured: committed assessments × criteria, in verdicts | `meta-rubric/within-budget`, silver; `with: {verdictBudget}` | Built |
| B8 | A criterion that a CEL rule can decide SHOULD be that rule instead | Cheaper and deterministic (§2.2) | Meta rule over candidates found in the question text, then a review criterion for the rest | `meta-rubric/judgement-only`, silver; `rubric-quality/needs-judgement` ([standards-graph.md](./standards-graph.md) §4) | Built |
| B9 | Two assessors reading the sources the rubric names SHOULD reach the same verdict | Reproducible judgement | Review criterion | `rubric-quality/answerable` | Built |
| B10 | A rubric SHOULD judge the coarsest subject that still gives each verdict one place to act: a kind rather than its fields, a rubric rather than its assessments | Grain sets the cost; the same move as the Field rubric this table doesn't have | Review criterion | `rubric-quality/right-grain` | Built |
| B11 | A criterion SHOULD NOT ask an assessor to predict what a run that can be made would show (a command works, a test passes, an agent following the steps reaches the outcome, a router picks the subject); make the run and check its result | Assessors guess and split where a run proves; round 2 of checklist triage split most on such criteria (D01M960H1N0PSBTJ428TSZG1PFF) | Review criterion; the regex grader counts "would" as judgement, so it cannot yet find these | `rubric-quality/needs-judgement`, revision 2 | Built |

**What is built for B7** is the measured half: `refreshVerdicts`, committed assessments × criteria,
the verdicts a full re-assessment costs. It needs no constants and reads only the repository. On
this repository, before the change:

| Rubric | Assessments | Criteria | Verdicts per refresh | Within 400? |
|---|---|---|---|---|
| `assessment-quality` (removed) | 385 | 4 | 1,540 | No |
| `rule-quality` | 292 | 4 | 1,168 | No: a finding |
| `scorecard-quality` | 62 | 4 | 248 | Yes |
| `sdlc-stage-quality` | 27 | 6 | 162 | Yes |
| `crate-design` | 19 | 4 | 76 | Yes |
| `testing-contract-quality`, `writing-quality`, `storybook-review-quality` | 11, 2, 1 | 3–4 | 33, 8, 4 | Yes |
| `rubric-quality` | 8 | 6 (4 when measured) | 48 | Yes |

**The token estimate, proposed.** For a rubric with S in-scope entities, k criteria and a monthly churn c
(the share of subjects whose evidence hash changed in the last month):

```
first pass  ≈ S × (B + k × V)
per month   ≈ S × c × (B + k × V)
```

B is the brief's size in tokens, measured from `seikika assess brief`; V is the tokens per cited
verdict, measured from committed assessments. Illustrative, chosen numbers (B = 8,000, V = 500,
k = 4, so 10,000 tokens an assessment):

| Rubric over | S | First pass | Per month at c = 20% |
|---|---|---|---|
| Our rules | 210 | 2.1M | 0.4M |
| Our fields | 411 | 4.1M | 0.8M |
| A 3,000-repo fleet | 3,000 | 30M | 6M |

Above budget, the rubric SHOULD **sample**: a stratified random sample per release, as the
adversarial review did ([meta-standards-review.md](./meta-standards-review.md) M1). This is why the
table has no Field rubric (`kind-purpose` judges a kind's fields in one assessment per kind), and
why it has no Assessment rubric.

#### 3.8.1 The rubric for rubrics

`rubric-quality` is declared in the package, on the `Rubric` kind, and reported by `review-rubric`
(advisory: no open finding is bronze, a current assessment silver, a clean, cited one with no doubts
gold). It merges this design with D01M8XH5HSWCWZE1TZ53R3AHZA9's, which was built in parallel. Its six
criteria are the judged rows above, and the two that decision added:

| Criterion | Question | Row |
|---|---|---|
| `needs-judgement` | Does every criterion ask something only judgement can settle, which no rule, scanner, run or other criterion on the same kind settles? | B8, B11 |
| `answerable` | Would two assessors who read only the sources the rubric names reach the same verdict on each criterion? Covers one ask per criterion, guidance that draws the line and examples that calibrate, whose form `meta-rubric` checks | B3, B4, B9 |
| `right-grain` | Does the rubric judge the coarsest subject that still gives each verdict one place to act? | B10 |
| `stable-subject` | Does an assessment under this rubric go stale exactly when something its criteria read has changed? | B5 |
| `covers-the-risks` | Do the criteria cover the main ways this kind of subject goes wrong? | D01M8XH5HSWCWZE1TZ53R3AHZA9 |
| `fails-when-it-should` | Where real assessments passed a criterion every time, is it earned? It reads the deterministic `alwaysPass` fact first | D01M8XH5HSWCWZE1TZ53R3AHZA9 |

It judges itself: `rubric:seikika/rubric-quality` is one of its subjects.

### 3.9 Assessment — scorecard `meta-assessment` (built); `review-assessment` removed

| Id | Statement | Why | Check | Codified as | Status |
|---|---|---|---|---|---|
| A1 | An assessment MUST name its assessor and suggest a fix for each finding | — | Meta rule | `meta-assessment/assessor-named`, `suggests-fixes`, bronze | Built |
| A2 | An assessment MUST cite evidence for its findings, and SHOULD cite it for every verdict | Supported, reproducible | Meta rule | `cites-for-findings` silver; `cites-everything` gold | Built |
| A3 | An assessment MUST be of the current subject (content hash) | Stale judgement is history, not evidence | Meta rule | `review-*/assessed`, silver | Built |
| A4 | A failing finding MUST stay open until re-assessed, even when its subject changes | A trivial edit mustn't hide a finding (M7) | Meta rule | `review-*/no-open-findings`, bronze (extended to stale reviews) | Built; extend |
| A5 | ~~A review MUST be by a different assessor than the assessment~~ Assessments are not reviewed. The rubric that guides every assessor is judged instead (§3.8.1) | Reviewing each assessment doubled the judgement spent per subject (§3.8) | — | `review-assessment` removed | Removed (D01M8XJEK8YFTC5R51AKQA6P33X) |
| A6 | ~~An assessment SHOULD be supported, complete, reproducible and actionable~~ Supported and actionable stay as form checks (A1, A2); reproducible moves to the rubric (B9) | As A5 | — | `assessment-quality` removed | Removed |

### 3.10 Declared connector — scorecards `meta-connector` (built), `health-connector` (new)

| Id | Statement | Why | Check | Codified as | Status |
|---|---|---|---|---|---|
| D1 | Every record a connector sends MUST be mapped, and the connector MUST have fixture records | — | Meta rule | `meta-connector/records-mapped`, `has-fixtures`, bronze | Built |
| D2 | Every mapped record SHOULD declare freshness and be refreshable | Stale data is visible and fixable | Meta rule | `freshness-declared` silver; `refreshable` gold | Built |
| D3 | A connector MUST have an owner | Stale data routes to the connector owner, not to 400 teams ([meta-catalog.md](./meta-catalog.md) §1) | Meta rule | `meta-connector/owned`, bronze | New (schema: connectors have no `owner:` today) |
| D4 | A connector's tool MUST be pinned to a version | The box pins what it carries ([seikika-and-tools.md](./seikika-and-tools.md)) | Meta rule | `meta-connector/pinned`, silver | New |
| D5 | A connector SHOULD be within its declared freshness on live data | Healthy | Health rule | `health-connector/fresh`, bronze | New |
| D6 | Most records SHOULD resolve to an entity (chosen: ≥ 90%) | Identity coverage ([identity-resolution.md](./identity-resolution.md)) | Health rule | `health-connector/resolves`, silver | New |
| D7 | A connector SHOULD ask for the least access that covers its records | Least privilege | Review criterion | `connector-quality/least-access` | New |

### 3.11 Waiver — new scorecard `meta-waiver`, kind `Waiver`

| Id | Statement | Why | Check | Codified as | Status |
|---|---|---|---|---|---|
| W1 | A waiver MUST cite a decision and give a reason | D01M7Y5VWNAWB8K1DNMY31KQPQ0 | Validate | `seikika validate` | Built |
| W2 | A waiver MUST expire, SHOULD run a bounded time, SHOULD still be needed, and a mitigated one's controls SHOULD pass | Azure Policy exemptions, cargo-deny, Kyverno ([root-findings.md §4](./root-findings.md#4-waivers-that-end)) | Validate (`expires:` required); a lapsed waiver waives nothing; meta rules | `meta-waiver/not-lapsed` (bronze), `still-needed` and `bounded` (silver), `mitigated-is-checked` (gold) (D01M8Z2FXGPT86NTKBEAVKGYMW1) | Built |
| W3 | A rule waived or rejected on many of its entities (Tricorder: > 10%) SHOULD be reviewed: the rule may be wrong | Waivers are evidence against the standard ([standard-rebellion.md](./standard-rebellion.md)) | Portal rule over waivers and the rebellion journal | `meta-voice/rules-heard`, gold, advisory (D01M8Z2FXGPT86NTKBEAVKGYMW1) | Built |

### 3.12 Not yet covered

Actions, views, authorization modules and packages are owned meta-catalog entities
([meta-catalog.md](./meta-catalog.md)) with no meta-standards here. They get rows when there are
enough of them in real portals to learn from, as rules and scorecards did (L1–L12).

### 3.13 Why the recursion stops, measured

An assessment's subject hash covers the subject's definition, and its rubric hash covers the rubric
that guided it. For `rubric-quality` the subject is a rubric, so:

| Event | What goes stale | Cost |
|---|---|---|
| A `rubric-quality` assessment is written | Nothing: no definition changed | 0 |
| A rubric other than `rubric-quality` is edited | Its one `rubric-quality` assessment, and every assessment written under it | 1 + that rubric's assessments |
| `rubric-quality` is edited | One assessment per rubric (8 here), its own included | 8 assessments, 48 verdicts |
| An assessment of any kind is written | Nothing: no rubric judges `Assessment` | 0 |

Before the change the last row cost an `assessment-quality` review per assessment, and each review
was itself an assessment. That recursion ended only because `assessment-quality` was scoped to
assessments of other rubrics.

**Measured, 2026-12-03.** An independent agent assessed all eight rubrics with `rubric-quality`
from `seikika assess brief`. It re-ran the brief after writing: `rubric-quality`'s own subject hash
was unchanged, and `assess check` reported `rubric-quality: 8 fresh, 0 stale, 0 missing` on two
more runs. No other subject went stale.

After merging with D01M8XH5HSWCWZE1TZ53R3AHZA9's rubric, a second assessor re-checked all eight
against the six merged criteria. It started from both earlier assessments' verdicts rather than
from nothing. The subject hash of `rubric-quality` was again the same before and after writing
(`517c61110f87`). The current verdicts:

| Rubric | needs-judgement | answerable | covers-the-risks | fails-when-it-should | right-grain | stable-subject |
|---|---|---|---|---|---|---|
| `crate-design` | pass | fail | pass | pass | pass | fail |
| `rubric-quality` (itself) | pass | fail | pass | pass | pass | fail |
| `rule-quality` | pass | fail | pass | pass | fail | fail |
| `scorecard-quality` | fail | fail | fail | pass | pass | pass |
| `sdlc-stage-quality` | pass | fail | fail | pass | pass | fail |
| `storybook-review-quality` | pass | fail | unsure | pass | pass | fail |
| `testing-contract-quality` | pass | pass | unsure | pass | pass | fail |
| `writing-quality` | pass | pass | pass | pass | pass | pass |

These verdicts are on `needs-judgement` revision 1. Revision 2 (B11, D01M960H1N0PSBTJ428TSZG1PFF)
also fails a criterion that predicts what a run could show, and stales that column until each
rubric is re-assessed. Under revision 2, `skill-quality` fails `needs-judgement`, `answerable` and
`stable-subject` (its assessment in `.seikika/assessments/rubric-quality/`).

The findings are recorded, not yet acted on. Each is in its assessment under
`.seikika/assessments/rubric-quality/`:
- `rule-quality` judges 287 rules at 1,148 verdicts per refresh, which `meta-rubric/within-budget`
  also flags deterministically. It is at the wrong grain. **Acted on**
  (D01M8Y571ZWW2ETYM027VJ8N5AX): its questions now belong to `scorecard-quality`, asked once per
  scorecard about its rules, at 366 verdicts in all ([standards-graph.md](./standards-graph.md)).
- `stable-subject` fails six times, and in each case the hash *misses* something a criterion reads.
  Examples: callers' `use` sites for `crate-design`, the connector code for `rule-quality`, and the
  `checks:` files for `sdlc-stage-quality`. Verdicts on those rubrics can stay fresh after they stop
  being true.
- The `answerable` failures are sources the rubric doesn't name, criteria that ask two things, and
  guidance and examples that draw different lines.

Fixing a rubric stales its assessments through the rubric hash. That is the intended price of a
change in judgement, and it is paid once per rubric edit, not per assessment.

**Known gaps in `rubric-quality`, from its own assessment.** It fails its own `answerable`:
`stable-subject` draws no line for how much an unhashed input must matter before it counts, and its
pass example (a crate hash) conflicts with the `crate-design` finding. It fails its own
`stable-subject`: `needs-judgement` reads the scorecards on the subject's kind, which the rubric's
hash doesn't cover. Both wait for the next edit of the rubric, which will stale its eight
assessments.

### 3.14 Language

| Id | Statement | Why | Check | Codified as | Status |
|---|---|---|---|---|---|
| L1 | Every maintained file in a detected programming language MUST have an explicit standards assignment | Contributors and agents need repository-specific guidance even for a language used by one script | Count eligible files whose effective language profile and matching dialects name no scorecard | `meta-language/has-standards`, bronze | Built, advisory by default |

The reserved `Language` kind gets its inventory from the same
[file resolver](./file-resolution.md) that answers `seikika resolve PATH` and
`seikika skills preflight PATH`. The denominator includes every detected
programming language with a profiled or unprofiled file, regardless of file count or
percentage of the checkout. Explicit exclusions and files the resolver ignores
are outside that denominator. A dialect can bring an otherwise ignored file back
into scope under the resolver's existing rules. Ambiguous paths can be
resolved through `languages.prefer` or `.gitattributes`.

The rule uses the scorecards declared by each file's effective `standards.viaLanguage`
and `standards.viaUnit` policy. An empty profile, tool list, review checklist, or skill
gives no scorecard assignment. A dialect contributes its declaration only for
paths it matches. Portal validation checks the scorecard references. The coverage
rule measures the declaration; the linked scorecards and
[`tools coverage` report join](./standards-coverage.md) supply conformance evidence.

The meta-scoring package's configured owner owns the card. To adopt it, enable
`languages: {}` or configure language profiles in the checkout's portal and
include `meta-scoring`. On a report, inspect `meta-language` for each affected
language's gap count and example paths. Use `seikika resolve PATH --portal .seikika`
to inspect the file's policy and `seikika tools coverage --path PATH` to find
native check candidates. Give each assignment an appropriate scorecard that the
team can run or assess. Then regenerate the report.

The self portal enforced the rule after closing the advisory pilot's gaps
([decision](../decisions/D01M9EMC19BJJWKMAD4QSF8HJ4G.md)).
After reviewing their starting gaps, operators can set
`languageStandardsAdvisory: false` on the package include
and establish a report baseline. The ratchet then requires bronze for new
languages in scope and compares regressions for existing ones. A portal with
an enforced minimum on new languages must declare `languages` and supply a
language inventory to the report gate, even if the checkout contains no
programming files. The resolver requires an existing checkout directory and
refreshes language records even with `--cache`, because roots and includes
can live outside the Git checkout. Upgrade the CLI with the package to get
the new coverage fields. Older language records preserve unknown coverage
until refreshed.

Use a baseline for a language root outside the Git worktree. Revision
comparisons need a root that can be checked out at the selected commit.

[Decision](../decisions/D01M9EGWTJ8WVY136PHK1P7PXTR.md) ·
[Inventory decision](../decisions/D01M9ESC8B24WJQB8BK270MJV42.md) ·
[Research and pilot](../research-log/2026-12-09-standards-for-every-detected-programming-language.md)

## 4. How Seikika ships it

### 4.1 One package, three families of cards

`packages/meta-scoring` stays the single home. The families keep the existing name prefixes, so a
reader can tell what a medal means from its name:

| Prefix | Means | Reads | Ratchet | Example |
|---|---|---|---|---|
| `meta-*` | Well-formed | The manifest, tests, fixtures | Gates, `newEntitiesAtLeast: bronze` | `meta-campaign` |
| `health-*` | Working on real data | Live results and history | Advisory | `health-kind` |
| `review-*` | Judged good | Assessments against a rubric | Advisory | `review-scorecard` |

New kinds fed by `seikika describe portal`: `Portal`, `Track`, `Campaign` and `Waiver`. New rubrics:
`model-quality` (on `Kind`), `track-quality`, `rubric-quality` and `connector-quality`, each with at
most four criteria (B6), applying B7 to themselves.

### 4.2 Parameters

```yaml
include:
  - package: packages/meta-scoring   # local copy
    with:
      owner: group:platform
      track: portal-quality
      kindBudget: 20           # P1, chosen
      fieldBudget: 30          # K6, chosen
      tracksBudget: 7          # T1, chosen
      rulesPerLevel: 7         # S6, chosen
      levels: [bronze, silver, gold]   # P3
      campaignMaxDays: 120     # C2, chosen
      campaignGraceDays: 14    # C4, chosen
      rubricTokenBudget: 2000000   # B7, first pass, chosen
      synonyms: [[owner, team, ownedBy]]   # P2
```

### 4.3 Out of the box

| Step | What the operator gets |
|---|---|
| `seikika init` | A pinned `meta-scoring` include in the generated manifest by default, including with `--yes`. The wizard accepts `none` to skip packages. `seikika install` fetches the package. |
| The track | `portal-quality`: "Standards people can trust, read and afford to keep" |
| A draft campaign | `meta-bronze`, `draft: true`: every rule, scorecard, kind and connector at `meta-*` bronze. The operator sets dates to start it |
| The report | The Health rail ([D01M8X97VNP9RWQ2N9CD8XBG9RP](../decisions/D01M8X97VNP9RWQ2N9CD8XBG9RP.md)) shows the three families with the meta-standard mark (D01M8VJY642P77N0NA8YQFRPZVC) |
| The skill | `plugins/seikika-operator` gains an `author-standard` skill that walks this table before a new track, scorecard, rule, rubric or campaign is written |
| Dissent | A meta-standard is a standard like any other: waive it with a decision, or challenge it through a hearing ([meta-standard-rebellion.md](./meta-standard-rebellion.md)) |

## 5. Build order

Each phase ends in an exit criterion that can be run.

| Phase | Work | Exit criterion |
|---|---|---|
| 1 | This table, reviewed | A decision accepts or amends it |
| 2 | **Partly done** (`meta-track`, `meta-campaign`, K6, S4–S6, B3, B4, B6, B7 measured, `rubric-quality`). Remaining: `owner:` on rubrics and connectors and `expires:` on waivers in the manifest schema; `describe portal` emits `portal`, `track`, `campaign` and `waiver` records; `meta-portal`, `meta-track`, `meta-campaign`, `meta-waiver` and the new `meta-*` rows (K5, K6, F4, F6, F8, S5, S6, R6, B3–B6, D3, D4) | Each new rule decides both ways on fixtures and is pinned by a test; `seikika report .seikika` has no new regression after `--update` |
| 3 | `describe portal --results` adds live facts; the `health-*` cards | The cards read Seikika's own results and the reference portal's, and stay out of the ratchet |
| 4 | The rubric cost estimate (B7) in `describe` and `assess brief` | The estimate for `rule-quality` is within a factor of two of the measured cost of the last review round |
| 5 | `seikika init` includes the package; the `author-standard` skill; a site page | A fresh `seikika init` portal reports all three families with no manual step |
| 6 | Outcome validity: a DX Benchmark in which fresh agents author a scorecard, a rubric and a campaign for an open-source fork, with and without the table | A pre-registered bar on reviewer-judged quality (`review-*`) and rubric cost, published win or lose ([dx-benchmarks.md](./dx-benchmarks.md)) |

## 6. Deliberately not done

| Not done | Why |
|---|---|
| Hard limits on kinds, fields, tracks or rules | No platform needs them; the numbers are chosen, so they advise at silver and gold and are parameters |
| Imposing a naming convention beyond the schema | Case is validated; vocabulary is the portal's, so P2 reads the operator's synonym list |
| Gating on health or review results | Live data and judgement aren't deterministic, and a gate on them would block unrelated changes (D71, D79) |
| Fixed level names | P3 asks for *one* vocabulary, not ours. Port's DORA scorecards and Cortex's templates use other names well |
| A rubric over every field | B7 applied to ourselves: judge fields once per kind |

## 7. Open questions

| # | Question |
|---|---|
| 1 | ~~Should `waiver.expires` be required for new waivers (a validate error), or a silver meta rule?~~ Settled: required by validate, and a lapsed waiver waives nothing (D01M8Z2FXGPT86NTKBEAVKGYMW1) |
| 2 | Do the chosen budgets (P1, K6, S6) hold on the reference portal, the starter and the federation examples? Measure before turning them into defaults |
| 3 | Should a met campaign *automatically* propose its graduation into a scorecard level (C4), or only report that it can? |
| 4 | Is `Portal` a kind, or are its rules better as checks on the meta track itself? |

## Sources

- Basili, Caldiera and Rombach, "The Goal Question Metric Approach" (1994) (via
  [meta-standards-review.md](./meta-standards-review.md))
- ISO/IEC Directives Part 2, verbal forms for requirements; [RFC 2119](https://www.rfc-editor.org/rfc/rfc2119)
  and [RFC 8174](https://www.rfc-editor.org/rfc/rfc8174) (from memory; not re-read for this document)
- Gawande, *The Checklist Manifesto* (2009) (secondary, via [thresholds.md](./thresholds.md))
- Port, [Scorecards: concepts and structure](https://docs.port.io/promote-scorecards/) (default levels,
  cumulative levels) and [blueprint properties](https://docs.port.io/build-your-software-catalog/customize-integrations/configure-data-model/setup-blueprint/properties/)
  (no property count limit stated) (vendor; read through search summaries)
- OpsLevel, [Getting started with rubrics](https://docs.opslevel.com/docs/getting-started-with-rubrics),
  [Maturity report](https://docs.opslevel.com/docs/maturity-report) and
  [How and when to use campaigns](https://opslevel.com/resources/how-and-when-to-use-campaigns) (vendor;
  read through search summaries)
- Cortex, [Scorecards](https://docs.cortex.io/standardize/scorecards) and
  [Create a scorecard](https://docs.cortex.io/scorecards/create) (vendor; read through search summaries)
- Backstage, [system model](https://backstage.io/docs/features/software-catalog/system-model) (core kinds;
  from memory)
- Google, [AIP-140 Field names](https://google.aip.dev/140) and
  [AIP-192 Documentation](https://google.aip.dev/192) (read through search summaries)
- DAMA-DMBOK data-quality dimensions (secondary; from memory)
- Zheng et al., "Judging LLM-as-a-Judge" (NeurIPS 2023), arXiv 2306.05685; Microsoft,
  [better LLM scoring white paper](https://microsoft.github.io/mcscatblog/assets/posts/better-llm-scoring/20260626_LLM1-5Scoring_WhitePaper.pdf);
  NVIDIA, [LLM-as-a-judge](https://docs.nvidia.com/nemo-helix/documentation/evaluate-models/metrics/llm-as-a-judge)
  (read through search summaries; the evidence for binary over graded scales is mixed)
- Grace et al., "Demystifying evals for AI agents" (Anthropic, 2026) (via
  [meta-standards-review.md](./meta-standards-review.md))
- Azure Policy, [exemption structure](https://learn.microsoft.com/en-us/azure/governance/policy/concepts/exemption-structure)
  (via [meta-standard-rebellion.md](./meta-standard-rebellion.md))
- This repository: `packages/meta-scoring/fragments/*.yaml` (the built rows),
  `crates/seikika-model/schema/manifest.schema.json` (name patterns, field types, no field cap),
  `crates/seikika-cli/src/init-catalog.yaml` (packages `init` offers today)
