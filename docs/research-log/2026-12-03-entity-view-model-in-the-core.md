---
date: 2026-12-03
pr: 349
commit: 973ec88dfc
---

# Entity view model in the core

D01M8YT5VTWYKZC6QMYJVC8XTW3, [entity-pages.md](../design/entity-pages.md) §7 step 1. The design was
prototyped first on the real `crate:seikika-api` snapshot (four tiers on one engine) and on nine
federated pages from the `seikika-org` scenarios (acquisition, version-skew, monorepo-components,
functional); §8.3 lists what that pressure test found.

**What was built.** `crates/seikika-api/src/view/`: owner, location and the next step per scorecard
(the report UI's `nextStep` rule, ported and unit-tested: unrun checks first, then failing rules at or
below the next level; `waived` passes, `skipped` and `unknown` never block).
`GET /v1/entities/{id}/view` and the MCP `entity_view` tool serve the whole view, built from the
caller-shaped entity and scores; the report embeds compact facts as `views`. The contract is
`entity-view.schema.json`, compiled into the binary. Child reports' `views` are validated before
they are merged, and a location is only ever an `http(s)` address.

**Measured on Seikika for Seikika.** 2,610 entities get view facts. The report grows from 503 KB to
533 KB gzipped (5.9%; 11.7% uncompressed). Owner, location and next steps cost about the same each.
`crate:seikika-api` now shows *Owner group:maintainers (portal owner)* and a *Source* link from the
new `repository` policy. GitHub Actions no longer show their publisher (`Swatinem`) as owner.

| Check | Result |
|---|---|
| `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings` | Pass |
| `cargo test --workspace --no-fail-fast` | Pass, skipping `confine::a_confined_connector_cannot_read_a_sibling`, which can't hold as root (this container) |
| `pnpm build`, `pnpm check:coupling`, report-ui `vue-tsc` | Pass |
| `seikika validate examples/reference-portal`, `seikika validate .seikika`, `seikika test .seikika` | Pass; 199 passed |
| `node npm/report-ui/scripts/federation-parity.mjs` | Pass (needs the CI tools on `PATH`; without `scorecard` the OpenSSF connector fails) |
| `scripts/security-smoke.py` | Pass |
| Ratchet `seikika report .seikika … --baseline .seikika/results.json` | No regressions; baseline updated |
| Schema: a view and its facts accepted, an unknown `next.state` rejected | Pass (`views_match_the_published_schema`) |
