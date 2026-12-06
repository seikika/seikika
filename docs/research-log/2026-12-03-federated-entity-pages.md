---
date: 2026-12-03
pr: 355
commit: 090df48ed8
---

# Federated entity pages

[entity-pages.md](../design/entity-pages.md) §7 step 6 (D01M8Z270N9Z9DDGHZ40NDTXJJ7). The core builds a
federated report per viewing portal from the `seikika-org` engine's output, with the v2 view keys,
and five new blocks in the `guide` template show them.

**Every scenario, every page.** `crates/seikika-api/tests/federated_pages.rs` evaluates the 16
scenarios in `examples/enterprise-federation/orgs/`. Their 26 parent views list 135 entities, and
each gets a page whose view facts match `entity-view.schema.json` and whose levels and rule
outcomes are in the scorecard definition they are read against. For every parent, and for each
child hidden from it in turn, the scenario is evaluated without that child
(`seikika_org::evaluate_visible`), and no `sources`, `findings`, `reported`, `results`,
`foreign`, page id or finding text names it. The check is structural: in acquisition, the
`design-system` scorecard shares its name with the hidden portal, so a text search for the bare
name would prove nothing; the finding-text check looks for the source paths through it. Further
tests show that counts and term meanings leave a hidden portal out, that each source shows the
version it runs, that an aliased record keeps its own fields and results, that a conflict shows on
its own entity only, and that the text form of Kumo's `dashboard`, seen from the CTO office, names
the steward, the alias, Kumo's own fields, the `term.steward` finding and the team that reports it.

**Rendered.** Storybook's *Pages/Federation* renders one page per level in §8.1 and all 152 pages
of the fixture, which adds three acquisition reports (commerce, ci-platform and a viewer without
design-system) to the parent views. The probe passed 7 stories at both widths in light and dark:
commerce's cards follow its `namespaces.order` (design, then ci); ci-platform's `focus` puts ci
first; the CTO office's `checkout-web` lists four sources that agree; Kumo's Workload shows its
alias, its facet and its finding; ui-kit's distinct Component shows the open `term.near` finding;
a viewer without design-system sees no element naming it; and every page renders with sections
and no block error.

**Found while building it.**
- Every federated page lacked next steps: the scorecard parsed from the engine's output had no
  `owner`, so parsing failed silently. 134 of the fixture's 152 pages now carry `next`.
- Two distinct terms can give the same entity id (holding-company's group view), so a page is keyed
  `@<qualifier>/<id>` there.
- The first render showed the portal header as JSON, because `portal` held an object; it is now the
  portal's title, as in a lone portal's report.

**Found by an independent review of the first candidate, and fixed.**
- Filtering hidden sources after the engine ran was not enough. The engine had counted them
  (version-skew's `namespace.skew` said "in 2 of 3 sources" with one hidden) and they shaped a
  term's meaning (divisional's Account stayed "distinct" with its other definition hidden). A
  finding's text named a hidden intermediate portal (deep-hierarchy's
  `consumer/payments/settlement` with payments hidden), and so did a page id
  (`@web/ui-kit/…` with web hidden). The engine now runs without the hidden portals, and the
  builder treats a source as visible only when every portal on its path is. A distinct term with
  one visible definition reads as that portal's own kind, since the viewer's own `terms` may still
  declare it distinct.
- Namespace cards took one definition from anywhere in the organization, so version-skew's cards
  named `ci@1` for sources running `ci@2` or `ci@3-draft`. Each card now reads the entity's own
  sources. A scorecard's definition was the first one seen, so storefront's gold was read against
  `ci@1`'s bronze and silver; another version now gets its own entry, titled with its levels,
  and sources are compared only when they run the same definition.
- Catalog aliases were ignored: the engine records an aliased record's own id (`ids`), and the
  builder reads the source by it.
- `entity.conflict` findings appeared on every entity of the term; conflicts now come from the
  view's `conflicts`, for their own entity.
- The collision sentence lacked its noun, and the text form now prints the sources' disagreements
  and agreement, and the team only where it isn't the owner.
