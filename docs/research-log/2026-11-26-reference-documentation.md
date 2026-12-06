---
date: 2026-11-26
pr: 146
commit: b8fbce0f53
---

# Reference documentation

- Compared Guide and Reference navigation, generated contract sources, release selection, and presentation using primary sources from Diátaxis, Google, Kubernetes, Stripe, GitHub, AWS, docs.rs, TypeDoc, MCP, and Starlight. [Reference documentation audit](../audits/reference-docs-2026-11-26.md)
- Built the CLI with Cargo and regenerated and verified the CLI and MCP fingerprint. The browser smoke test matched the built-in MCP tool links to `seikika describe` and verified an enum argument and its CLI deep link. The CLI tests and all 142 maintainer portal assertions passed.
- `pnpm docs:build` built the Starlight site and Storybook. The Chromium smoke test verified both top-level sidebar groups, all six Reference destinations, the existing HTTP and CLI deep links, mobile keyboard navigation, and the Reference home and MCP table widths at 390 pixels. Seikika's `maintainer-site` scorecard reached gold on all four new pages.
