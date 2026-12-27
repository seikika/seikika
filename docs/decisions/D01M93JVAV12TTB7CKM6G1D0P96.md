---
id: D01M93JVAV12TTB7CKM6G1D0P96
decided: 2026-12-05T17:20:00Z
---

# Interactive docs pages are tested in a browser, on the built site

## Context and Problem Statement

This is a maintainer SDLC standard for the docs site's interactive pages. It extends
[correctness testing](../design/correctness-testing.md) and leaves the
[Storybook review standard](../design/storybook-review.md) and
[module coupling](../design/module-coupling.md) as they are. The design is
[frontend.md](../design/frontend.md#interactive-docs-pages). This decision is about the box: what evidence
the docs site's own UI must carry.

**Problem.** The docs site hydrates Vue islands that run Seikika's engines, compiled to
WebAssembly, in the reader's browser: the connector workbench, guided tour and fault lab, the
federation playground, scenario pages and evolution simulator, and the CLI reference filter. None
had a rendered test or a story:

- The data scripts (`connector-sandbox-data.mjs`, `federation-data.mjs`) test the engines in Node, not
  the pages.
- The one Storybook is `@seikika/astro-report`'s. It may not import the site's components, because
  reusable packages may not depend on the docs site.
- No standard asked for browser evidence. `maintainer-storybook-review` scores declared review plans,
  testing contracts were opt-in, and `.vue` had no tooling review.

The first browser run found five kinds of defect:

- the workbench was 32 px wider than a 390 px phone;
- the session log and five federation scroll areas could not be reached by keyboard;
- the workbench and evolution tabs, and the evolution examples, had no arrow keys;
- the CLI reference's labels failed contrast;
- the workbench's tab panel had no tabpanel role.

## Decision Outcome

**Decision.**

| Question | Answer |
|---|---|
| What is covered? | Every component that a page under `npm/site/src` hydrates with a `client:` directive (an island). Its child components are covered through it |
| What evidence must it have? | A testing contract in `.seikika/testing/contracts.yaml` that names the island in `implementation`. Its tests must include `npm/report-ui/scripts/docs-simulators.mjs`, which runs in `pages.yml` on the built site |
| What must the test check? | The reader's main task, through user-facing locators. Where the build or native code computed the same result, it must match: conformance verdicts, the tour's claims, the replay hashes `sim.rs` pins, and each scenario's tests. Also, for each page: no script error; keyboard operation, with tab lists and radio groups using arrow keys and one Tab stop; no horizontal overflow at 390 px; and no serious or critical axe-core WCAG A/AA violation inside the islands, in the light and dark themes |
| How is coverage enforced? | `npm/site/scripts/check-islands.mjs` fails CI when an island is in no such contract. `maintainer-testing` scores the contracts |
| Why not Storybook? | An island depends on the site's generated data and WebAssembly, and a story would need `@seikika/astro-report` to import the site. The built page is what readers get. A component that moves into `@seikika/ui` gets stories and the Storybook probe there |
| What does it not establish? | Usability with real readers, screen reader output, Firefox or Safari, and visual regressions. Expressive Code's `<pre>` blocks have no `tabindex` site-wide; that is a separate site fix, outside the islands this scan covers |

## Consequences

**Consequences.**

- A new interactive docs page fails CI until it has a contract and a browser test.
- The docs site's `.vue` files are not type-checked: the site has no `tsconfig.json` or `vue-tsc` step.
  The `.vue` tooling review in `.seikika/coverage.json` records this gap.
- `npm/site/src/lib/rove.ts` is the one keyboard helper for tab lists and radio groups in these pages.

## Confirmation

**Evidence.**

| Claim | Source | Verified |
|---|---|---|
| Reusable npm components may not depend on the docs site | [module-coupling.md](../design/module-coupling.md), `pnpm check:coupling` | Read |
| `maintainer-storybook-review` scores declarations, not stories | `.seikika/standards/storybook.yaml` | Read |
| The seven defects above, and their fixes | `node npm/report-ui/scripts/docs-simulators.mjs` before and after, against `npm/site/dist` | Run |
| The browser checks fail without the engine | The same run with `connectors/seikika-connect.wasm` removed from `dist`: five checks failed | Run |
| `check-islands.mjs` finds every island | With no contracts, it listed all seven islands and exited 1 | Run |
| Tab lists move between tabs with Left and Right (wrapping) and optionally Home and End | [WAI-ARIA APG tabs pattern](https://github.com/w3c/aria-practices/blob/f14b2490a672/content/patterns/tabs/tabs-pattern.html) | Read |
| Radio groups move with the arrow keys | WAI-ARIA APG radio group pattern | Unverified: its source file was not found at the path tried |
