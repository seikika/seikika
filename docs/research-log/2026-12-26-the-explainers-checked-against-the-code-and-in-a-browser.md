---
date: 2026-12-26
---

# The explainers checked against the code and in a browser

Two documentation pages explain Seikika with interactive pictures:
[what belongs in the core](../../npm/site/src/content/docs/maintainers/architecture.mdx) for
maintainers and
[how it works and how to switch](../../npm/site/src/content/docs/operators/how-it-works.mdx) for
operators. This entry records what the measurement behind the first page found, and what was
exercised. Design: [frontend.md](../design/frontend.md). Decision: D01MARC6N546GGPQ37NTQ4F9GHB.

## The core is separate, but it is not small

`node npm/site/scripts/architecture-data.mjs` reads `cargo metadata`. The core is every workspace
crate that `seikika-cli` links, measured in lines of Rust, with test files left out and inline tests and
comments counted, at 3f3690ba.

| Part | Crates | Lines |
|---|---|---|
| Core | 14 | 120,785 |
| Connectors and surfaces | 18 | 23,776 |

No connector or surface is linked into the core. The core still names products: GitHub and GitLab
pipelines (1,656 lines), Kubernetes workloads (1,024), secret stores (894), GitHub and GitLab forges
(333) and GitHub sign-in (88). Sign-in and notifications are entirely in the core. The page says so.

## What was exercised

- The unit tests of the picture layouts and of both data scripts, including their failure cases.
- The built site in Chromium through `npm/report-ui/scripts/docs-simulators.mjs`: each explainer by
  pointer and keyboard, axe in light and dark, and overflow at 390 pixels.
- That run caught a real defect: the tick drawn by CSS joined each checkbox's accessible name. The
  tick now has empty alternative text.

## Limits

No screen reader and no maintainer or operator has used the pages yet. Lines of code measure size,
not coupling or difficulty.
