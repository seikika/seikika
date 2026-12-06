---
date: 2026-11-20
pr: 8
commit: 375992617c
---

# Docs site by persona

**Context:** D63, D87, D91

The public sidebar now leads with the four SDLC layers. New pages: `operators/` (build a portal), `authors/` (publish a standard), `users/` (use a portal), `maintainers/` (build Seikika). `astro build` emits 14 routes: 12 content pages, `report-hosted`, and the 404. `maintainer-site`: the four new pages are gold, and the edited pages stay gold. Against `seikika serve examples/reference-portal --fixtures`: `seikika owner repository:ledger --as alice` returns the unverified `group:payments` claim (CODEOWNERS names `@acme/platform`); `seikika score repository:checkout-web --as bob` reports `ownership` bronze with `branch-protected` failing; `seikika explain` on that rule returns the fix; `seikika scorecard ownership --level none` without a user is 401. Ratchet before `--update`: four new gold entities, no regressions, baseline stale

**Notes:** The package registry (Q15) and a tagged Seikika release are still open, and the persona pages say so
