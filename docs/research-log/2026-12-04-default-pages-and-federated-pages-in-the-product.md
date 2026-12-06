---
date: 2026-12-04
pr: 357
commit: 2aa1c01ee7
---

# Default pages and federated pages in the product

**Conclusion.** A kind with no `display` now gets a useful page, and a root portal's
`seikika report --tree` now carries the federation keys that the scenario harness proved
(entity-pages.md §7, steps 7 and 8). The served portal still does not compose its sources.

**Tier 0, audited on this repository's portal.** 10 of the 41 kinds in `.seikika` have entities
but no `display.facts`. Before this change their pages featured nothing. All 10 now feature the
fields their scorecards read; for example, Kind features `fixtureEntities`, `tested`, `described`
and `ownFields`, and Campaign features `described`, `days`, `milestones` and `daysPastEnd`.
The pages were read in a browser before and after the change. These defaults changed as a result:
- facts with no value are named once;
- field and relation names read as words, by one rule in Rust, the kit and the report UI;
- a path with no link says which policy would link it;
- objects show as pairs and uniform record lists show as tables;
- the facts card names the common source once;
- owners drop the `group:` prefix.

**Federation, checked against the harness.** `tests/org_full_stack.rs` writes seven scenarios out
as checkouts, runs `report --tree --fixtures` and compares the root's pages with
`federated_overlay` over the in-memory evaluation. The first run differed only in namespace
versions: the CLI found packages only from included files below a `seikika-package.yaml`, while
the exported scenarios include packages as `{package: …}` entries, whose fragments are labelled
`name:file`. Reading the root manifest's package entries fixed this.

The deep-tree test then exposed the cost of a per-source copy. A chain of 150 portals that all
report one entity produced a 35 MB overlay, over the 16 MiB publication limit, and composing every
parent's view took about 170 s. The tree now composes the root's view only
(`seikika_derive::compose::compose_view`) and writes each page once with a per-source index. The same test
runs in about 1 s.

The composition engine moved from `seikika-org` to `seikika_derive::compose`. `seikika-org` is
unpublished, and `cargo package -p seikika-cli` refuses a dependency that has no version.
`seikika-org` re-exports the engine, so the scenarios still compose with the same code.

A child's entity page in the acquisition scenario's rendered report shows:
- the term's steward as owner;
- the CI namespace card with `ci 2.1.0`;
- the four reporting portals with their package versions;
- agreement on CI baseline;
- the `term.steward` finding.

**Checks run.**
- `cargo test` for `seikika-api`, `seikika-model` and `seikika-cli` (`org_full_stack`, `component_tree`).
- `pnpm build` and `pnpm check:ui`.
- The Storybook probe: 688 of 688 views.
- `catalog-extensions.mjs`.
- The report-ui `smoke.mjs` entity checks, with OpenFGA; its later package-guide step needs a fresh site build.
