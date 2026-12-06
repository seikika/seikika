---
date: 2026-12-03
pr: 343
commit: cf48dd17c2
---

# Kind display, the grid's column menu and the assessment page

Kinds now declare what readers see first (D01M8XGKQQY4MWEVQRZFPW3BR0E,
[kind-display.md](../design/kind-display.md)). All 31 non-meta kinds in Seikika for Seikika and the
kinds of four first-party packages declare a `display`. `seikika validate .seikika` reported 0
errors, `seikika test .seikika` passed 192, and `scripts/validate-parity.py` matched on 47 cases,
four of them new `display` cases. The AG Grid, MUI X, Backstage and Port comparison in that
document is secondary: it relies on earlier reading of their public docs and was not re-checked here.

Checks on the branch:
- **Storybook probe:** 162 stories × 4 views passed (648), including new contracts for a kind's
  cards and its grid's column menu and filter. The assessment contracts follow the new headings.
- **Other checks:** smoke, `federation.mjs`, `federation-parity.mjs`, `pnpm check`,
  `pnpm check:coupling`, the kit's node tests (16), `vue-tsc`, `cargo clippy` and
  `scripts/check-generated.sh` all passed.
- **`cargo test`:** everything passed except `confine::a_confined_connector_cannot_read_a_sibling`.
  That test can't pass in this container because it runs as root, which reads any process's
  environment.

An independent Open Code Review of each commit found one must-fix: the rail's arrow keys caught
keys typed in the new kinds filter. It also found these should-fixes:
- extension fields (`ci.coverage`) showed "—", because they are stored nested;
- an object field was accepted as a fact;
- "Edit filter…" focused a row in any grid on the page;
- the kit README described header-grip arrow keys that no longer exist.

All are fixed. The probe then caught a group row's count inside its button, which broke the
button's accessible name. It also caught a redacted fact shown as "not recorded"; that one is fixed
too. A redacted fact now shows its lock and who can see it on cards, in the grid and on the entity
page.

The probe and smoke contracts follow the redesign:
- the assessment headings and links are renamed;
- links are scoped to `#report-body`, because the rail now holds the same kind links and they are
  hidden on narrow screens;
- smoke waits for the first visible `h2`, because the kind-chip list and its heading are hidden on
  wide screens, where the rail lists the kinds.

Regenerating the fixtures surfaced two problems that were not from this branch:
- **Citations depended on what was checked out.** An assessment's bare file-name citation counted
  files in git-ignored nested checkouts (`examples/openfga-portal/checkout/AGENTS.md`), so
  `cites-everything` failed locally on two `sdlc-stage` assessments. Nested repositories are now
  skipped, and a unit test pins this.
- **The OpenFGA baseline predates anchor checks.** The workspace connector now checks `#anchor`
  links (#335), and upstream `docs/check/README.md` links to a missing `#ttu-rewrite-examples`.
  That example's baseline accepts the finding.

`s4s-assessments.json` stays at main's copy. The assessment reader-task stories open runs that are
no longer in the repository, such as the failed `seikika-authz` review and a stale same-assessor
review, and a regenerated copy loses them.
