---
title: Federation across teams
description: See how the checkout team combines front-end, back-end and security checks while each department manages its own standards.
---

Your team is getting ready to release a change to checkout. The web bundle is 212 KB, under the front-end team's 250 KB limit. The checkout API responds to 99% of requests in 180 milliseconds or less, well within the back-end team's 300 ms limit.

Would you ship it? The security team found a critical vulnerability in the checkout API.

You could put all three checks in one portal. But the security team needs to find critical vulnerabilities across every product. Your team needs to see everything that affects checkout, from the size of the web bundle to who's on call if the release goes wrong.

In this example, each department runs its own portal and publishes its standards as a package. The checkout team adds five standards packages to the shared service catalog, one each from front-end engineering, back-end engineering, quality assurance, operations and security. When the security team changes a rule, the checkout team can adopt the updated package without rewriting the rule.

Engineering leadership brings the six portals together in a parent portal. This is **federation**. The same vulnerability appears in the security team's view, the checkout team's view and the engineering overview.

Explore “Functional departments, each owning one layer” in the [federation catalog](/federation/).

## Who owns what

| Question | Manifest key | Where it is checked |
|---|---|---|
| Who owns a kind's meaning? | `kinds[].owner` | Shown in reports and federated views |
| Can another team add fields to it? | `kindExtensions`, closed with `kinds[].extensible: false` | `seikika validate` |
| Does a word mean the same thing in two portals? | `federation.terms` | `seikika validate --tree` |
| Must every shared word be decided? | `federation.strictTerms` | `seikika validate --tree` |

## Extend a kind under your own namespace

The checkout team can tell who supplied each measurement. The front-end team records bundle size in `fe.bundleKb` and the back-end team records response time in `be.p99ms`. You can use the same technique to add build times to a service catalog.

In the example below, the platform team owns the `Service` kind and the continuous integration (CI) team tracks build times. The CI team adds its fields under a name it controls, `ci`. This is its **namespace**. In the rule below, `entity.ci.minutes` is the build time in minutes. The service meets the rule if the CI team supplied a time and the build took ten minutes or less.

Each kind has one owner. If the owner allows extensions, other teams can add fields under their own namespaces. In Common Expression Language (CEL), read an extension field as `entity.<namespace>.<field>`.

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

Two services fail the rule. One took eleven minutes to build. The other has no build time in the catalog. Before you ask a team to speed up its build, check whether `ci.minutes` has a value.

Keep these details in mind when you add your own fields.

- An extension adds fields to existing entities. The kind’s `identityFrom` still determines which entities exist.
- Every entity of the kind has each namespace as an object, empty when there is no data, so `has(entity.ci.minutes)` is always safe to ask.
- Two extensions with one namespace merge only when they have the same owner. With different owners, `seikika validate` reports `extension.namespace` and lists both.
- A namespace can't shadow a base field (`extension.namespace`) or be `id` (`extension.reserved`), and a kind with `extensible: false` refuses extensions (`extension.closed`).
- An extension's `sources` can name only fields it declares (`extension.sources-field`) and sources its own map rules read, or `native` (`extension.source`).
- A scorecard rule, `appliesTo` or computed field that reads `entity.ci.covrage` when no such field is declared is `cel.field`, rather than silently false under `has()`.
- A `set` key the kind doesn't declare is dropped, so `seikika derive` reports `map.unknown-field`. An extension rule whose ids match no entity is `map.no-match`.

## Declare what a word means

The checkout team and all five departments use the architecture team's definition of `Service`. The parent portal inherits that definition. It can combine the records for `shop/checkout-api` without anyone having to declare what a service is a second time.

What if two teams use the same word for different things? A platform team might call a deployable unit a component, while the team maintaining a React library calls a button a component. Each kind name must be unique within a portal. Across portals, the parent can declare which names have the same meaning and which to keep separate.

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

## Explore different team structures

Try the [federation playground](/federation/playground/) or browse the sixteen organizations in the [federation catalog](/federation/). If a team moves, a standard changes or teams start with separate portals, follow [Changing a federation safely](/concepts/federation-evolution/) and try each step in the [evolution simulator](/federation/evolution/).

## Related designs

- [Enterprise federation design](https://github.com/seikika/seikika/blob/main/docs/design/enterprise-federation.md): the decision, the research and the test harness.
- [Component portals in a monorepo](https://github.com/seikika/seikika/blob/main/docs/design/component-portals.md): how `federation.components` builds the tree.
- [Federation inventory](https://github.com/seikika/seikika/blob/main/docs/design/federation-inventory.md): catalog aliases for one entity observed by two portals.
- [Federation evolution design](https://github.com/seikika/seikika/blob/main/docs/design/federation-evolution.md): reorganizations as joint-then-commit, standards as expand-migrate-contract, and peers without a root, with the measurements behind the simulator.
