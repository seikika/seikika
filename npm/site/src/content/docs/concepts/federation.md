---
title: Federation across teams
description: How kind extensions, namespaces and declared terms let many teams' portals compose into one view without overwriting each other.
---

Federation lets each group in an organization run its own Seikika portal for its own slice of standards, and lets a parent portal compose those portals into one view. A platform team scores every repository on its standard, a division scores its own services, and the CTO's office sees all of it. This page covers the three manifest features that make the composition safe. To see them in sixteen organization structures, browse the [federation catalog](/federation/) or open the [playground](/federation/playground/). When teams move, a standard changes, or teams adopt Seikika before there is a root portal, [Changing a federation safely](/concepts/federation-evolution/) explains how to change the federation without passing through an invalid state. The [evolution simulator](/federation/evolution/) shows each step.

## Who owns what

| Question | Manifest key | Where it is checked |
|---|---|---|
| Who owns a kind's meaning? | `kinds[].owner` | Shown in reports and federated views |
| Can another team add fields to it? | `kindExtensions`, closed with `kinds[].extensible: false` | `seikika validate` |
| Does a word mean the same thing in two portals? | `federation.terms` | `seikika validate --tree` |
| Must every shared word be decided? | `federation.strictTerms` | `seikika validate --tree` |

## Extend a kind under your own namespace

A kind has one owner. Other teams add fields under a namespace they own. The fields fold into the kind as `<namespace>.<field>`, and CEL reads them as `entity.<namespace>.<field>`.

```yaml
kindExtensions:
  - kind: Service
    namespace: ci
    owner: group:ci-platform
    fields:
      signed: {type: boolean}
      minutes: {type: integer}
    map:
      - from: gitlab-ci/pipeline
        id: "'service:' + record.project"
        set: "{'signed': record.signed, 'minutes': record.minutes}"
scorecards:
  - name: ci-baseline
    kind: Service
    owner: group:ci-platform
    levels: [bronze]
    rules:
      - {name: fast, level: bronze, check: "has(entity.ci.minutes) && entity.ci.minutes <= 10"}
```

- An extension's map rules decorate entities. They never create them: the kind's `identityFrom` still determines which entities exist.
- Every entity of the kind has each namespace as an object, empty when there is no data, so `has(entity.ci.minutes)` is always safe to ask.
- Two extensions with one namespace merge only when they have the same owner. With different owners, `seikika validate` reports `extension.namespace` and lists both.
- A namespace can't shadow a base field (`extension.namespace`) or be `id` (`extension.reserved`), and a kind with `extensible: false` refuses extensions (`extension.closed`).
- An extension's `sources` can name only fields it declares (`extension.sources-field`) and sources its own map rules read, or `native` (`extension.source`).
- A scorecard rule, `appliesTo` or computed field that reads `entity.ci.covrage` when no such field is declared is `cel.field`, rather than silently false under `has()`.
- A `set` key the kind doesn't declare is dropped, so `seikika derive` reports `map.unknown-field`. An extension rule whose ids match no entity is `map.no-match`.

## Declare what a word means

Within one portal a kind name is unique, and a second declaration is an error that lists both owners. Across portals the same word is common, and only the owners can say whether it is one concept. A parent declares it for the portals below it:

```yaml
federation:
  components:
    web: {directory: web}
    kumo: {directory: kumo}
  terms:
    Service: {meaning: shared, steward: "group:cto", aliases: {kumo: Workload}}
    Component: {meaning: distinct, note: The platform's components are deployables; the UI kit's are React components.}
  strictTerms: true
```

| Meaning in a view | When | What the view does |
|---|---|---|
| `inherited` | One owner (or one identical definition) uses the word in several portals | Merges, with no declaration needed |
| `shared` | Declared | Merges entities with the same ID, and checks that the merge is safe |
| `distinct` | Declared | Keeps each source's entities apart, labelled `Kind@source` |
| `collision` | Two owners use the word and nobody decided | Keeps them apart, and reports a warning (an error with `strictTerms`) |

A decision made in a lower portal travels up. An ancestor honours it unless it declares the same word itself, so the team that owns a monorepo can decide about its own words.

## What `validate --tree` reports

| Code | Severity | Meaning |
|---|---|---|
| `term.conflict` | error | Two portals below declare one word differently, `shared` in one and `distinct` in the other |
| `term.overrides` | warning | This portal's declaration overrides a descendant's, which is ignored here |
| `term.steward-conflict` | error | Two portals name different stewards for one word |
| `term.alias-conflict`, `term.alias-ambiguous` | error | One source's kind is aliased to two kinds, or to two words |
| `term.alias-shadow` | error | An alias would merge two kinds of one source into one word |
| `term.alias-distinct` | error | A `distinct` word has aliases, which merge |
| `terms.ignored` | warning | `terms` or `strictTerms` on a portal where they apply to nothing |
| `term.collision` | warning, or error with `strictTerms` | Two owners use a word nobody declared |
| `term.near` | warning | Undecided words that differ only in case, separators or a plural |
| `term.incompatible` | error | A shared word's base field has two types |
| `namespace.clash` | error | A shared word's namespace has two owners, so one would overwrite the other |
| `namespace.breaking` | error | One owner's published field changed type between versions in use |
| `namespace.skew` | note | Some sources run an earlier version of an extension |
| `term.steward` | note | A source still owns its own definition of a shared word |

## Check a tree

Run from the directory that holds the root's `.seikika` manifest:

```sh
seikika validate .seikika --tree
seikika report .seikika --tree -o web --out /tmp/federated-report
```

## Share a standard across reports

A platform team can score repositories before their owners run their own portals. When a team adopts the same standard, declare it under `federation.standards` in both manifests and link the same repositories with `catalogAliases`.

In the platform portal, list the team report sources as `adopters`. In each team portal, use `role: adopter` and set `authority` to the platform report source. Give that source a `maxStaleness` limit. The team report can then compare its score against the rest of the fleet when the publication is current and the standard's version and definition agree. The platform portal keeps its own score alongside team publications.

The [GitLab walkthrough](https://github.com/seikika/seikika/tree/main/examples/gitlab-federal-adoption) includes both manifests and a replay that shows adoption, a version mismatch, and a team catching up. Use a CLI whose manifest schema includes `federation.standards`.

`validate --tree` exits non-zero when any portal is invalid or any vocabulary finding is an error. `--format json` adds a `vocabulary` array with each composing portal's findings. Each scenario page in the [federation catalog](/federation/) shows the commands that write that scenario out as a checkout to try this on.

## Related designs

- [Enterprise federation design](https://github.com/seikika/seikika/blob/main/docs/design/enterprise-federation.md): the decision, the research and the test harness.
- [Component portals in a monorepo](https://github.com/seikika/seikika/blob/main/docs/design/component-portals.md): how `federation.components` builds the tree.
- [Federation inventory](https://github.com/seikika/seikika/blob/main/docs/design/federation-inventory.md): catalog aliases for one entity observed by two portals.
- [Federation evolution design](https://github.com/seikika/seikika/blob/main/docs/design/federation-evolution.md): reorganizations as joint-then-commit, standards as expand-migrate-contract, and peers without a root, with the measurements behind the simulator.
