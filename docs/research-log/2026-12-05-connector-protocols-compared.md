---
date: 2026-12-05
pr: 386
commit: 6fdca7ba42
---

# Connector protocols compared

Public pages under `npm/site/src/content/docs/compare/protocols/`: one grid and eight comparisons,
published to gather corrections. Each page carries a `.github/ISSUE_TEMPLATE/protocol-comparison.md`
link. Every cell cites lines at a pinned commit. The sources were cloned into a scratch directory
and only read; nothing from them was run.

| Protocol | Repository and commit | Version |
|---|---|---|
| Airbyte | `airbytehq/airbyte-protocol` `79375c2`, `airbytehq/airbyte` `128c721` | 0.19.0 (YAML says 0.3.2) |
| Singer | `singer-io/getting-started` `f795829`, `singer-python` `f9c3c18`, `singer-tools` `46dd535`, `meltano/hub` `6f59eda` | Spec 0.3.0 |
| Port Ocean | `port-labs/ocean` `a7cf416` | 0.66.0 |
| Backstage | `backstage/backstage` `19f610e` | 1.58.0-next.1 |
| Crossplane | `crossplane-runtime` `1a3c847`, `crossplane` `ced9af6`, `upjet` `9bbe68d`, `uptest` `5c8d996` | v2 main |
| Terraform | `hashicorp/terraform` `ae1d170` (v1.17.3), `go-plugin` `415e29b`, `terraform-plugin-testing` `820f18f`, `opentofu/registry` `8bee729` | Protocol 6.11 |
| MCP | `modelcontextprotocol/modelcontextprotocol` `e1effa0` | 2026-07-28 |
| LSP | `microsoft/language-server-protocol` `78d0093` | 3.18 |

| Check | Result |
|---|---|
| Every GitHub link on the nine pages, checked against the local clones and `git cat-file` | Each file exists at its commit and each line anchor is within the file. This checks that anchors exist, not that they support the claim |
| An independent review of the staged pages: at least 12 cells across 6 pages opened at their cited lines, and the grid compared with the detail pages | It found claims the cited lines did not support. All were fixed before commit: an unreleased version called shipped, Seikika's handling of unknown keys stated one-sided, the Ocean deletion guard overstated, the Crossplane timeout, MCP's subscription change, Ocean's counts and six citations |
| `seikika skills check .seikika/writing-skill.json` on the nine pages, `compare/index.md` and `reference/connector-protocol.md` | All six rules pass on each |
| `pnpm docs:build` | 3,574 pages built |
| Playwright, the "Fact-check this page with your agent" prompt on `/compare/protocols/` and `/compare/protocols/mcp/` at 1280 and 390 px | The copy button copies the two-sentence prompt as one line, without the `text wrap` meta; the block wraps with no page overflow |
| Playwright at 1280 and 390 px wide, `/compare/protocols/` and `/compare/protocols/mcp/` | No horizontal page overflow and no page errors |

Counts with limits. The Terraform Registry and the OpenTofu registry website are blocked here, so
the provider count (4,893) comes from the `opentofu/registry` Git tree. The Crossplane provider
count came from GitHub search, which cannot be pinned, so the page cites Upjet's own claim instead.
The LSP implementor lists are self-reported. MCP's registry count lives only in the live registry
and is not given. Airbyte's socket-mode speedup is Airbyte's own claim.

A trial of the fact-check prompt: a fresh agent was given the LSP page's two-sentence prompt, with the local source in place of the undeployed URL and no permission to push. It checked about 90 claims and wrote a patch: LSP claims stated as rules that are recommendations (crash restart, process-ID exit, channels, versioned edits), a meta-model claim the spec does not make, three weak citations, and three Seikika cells (per-kind versus connector-wide cursors, the explicit wire-major selector and open `capabilities`, `partial` at best). Each was confirmed at its cited lines and applied; the Seikika fixes apply to all eight pages. The agent said the prompt was enough to act on, and noted it does not mention this repository's own page check or review trailer.

Not run: the "Try both on the same input" evaluation on each page. Each one is labelled a proposal.
