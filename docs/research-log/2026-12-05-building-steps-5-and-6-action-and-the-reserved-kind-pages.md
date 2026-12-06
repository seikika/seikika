---
date: 2026-12-05
pr: 341
commit: e5f4fcf8a8
---

# Building steps 5 and 6: Action and the reserved-kind pages

| Check | Result |
|---|---|
| `seikika serve examples/reference-portal --fixtures`, then `seikika get action:acme/install-approved-app --as user:dave` | Returns the entity from `connector:seikika`, with `actsOn` → `kind:acme/Repository` |
| S4S `seikika report -o web`, opened in Chromium | Scorecard, Rule, Kind, Field, Portal, PortalConnector, Track, Campaign, Rubric and Action pages draw an `own` section through the page engine; `#scorecard/maintainer-crate` rewrites to `#entity/scorecard%3Aseikika%2Fmaintainer-crate`; no console errors |
| Reference portal `seikika report --fixtures -o web` | `group:payments` lists what it owns (Payments API, bronze), its subgroup and its member; `user:alice` lists her group and what it owns |
| `npm/report-ui/scripts/model-routes.test.mjs` | 2 passed: model pages are the one address; actions and older reports keep their routes |
| `vue-tsc --noEmit`, `node --test` in `npm/report-ui`, `pnpm check:coupling` | Pass |
| `cargo test --workspace --no-fail-fast`, clippy | All pass except the environmental `confine` test; `federation-pages.json` regenerated, adding only `pageTemplates.model`; clippy clean |
| `scripts/validate-parity.py`, reference portal `validate.py` and `reference.py --check` | 50 checks, 0 mismatches; pass |
| S4S report against `.seikika/results.json` | No regression after splitting `page::resolve` and `model::records`, which `short-functions` and `simple-functions` caught |
| Storybook fixtures | Not regenerated: they predate the `model` page, so the stories and the probe still exercise the dedicated views, as an older report does |
