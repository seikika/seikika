---
date: 2026-12-03
pr: 348
commit: 0783b0b9c0
---

# Public pages on federation evolution

Two pages explain the federation evolution design to readers of the site:
- [Changing a federation safely](../../npm/site/src/content/docs/concepts/federation-evolution.md) is the concept page.
- [Change without a coordinator](../../npm/site/src/content/docs/philosophy/change-without-a-coordinator.md) is the philosophy page.

The evolution simulator is now linked from the sidebar and from the federation concept page; before this, only a button on `/federation/` led to it.

| Check | Result |
|---|---|
| `seikika skills check .seikika/writing-skill.json site-page:…` on both pages and `concepts/federation.md` | All six rules pass on each |
| `astro build`, then both pages at 390 px in Chromium | Built; no horizontal overflow, no console errors, headings in order |
| The accept flow the philosophy page names, on a scratch copy of `examples/repo-portal-starter` with `has-readme` tightened from 50 to 5000 words | `seikika report . --baseline results.json --update` exits 1 with one regression. Adding `--accept repo-hygiene` exits 0 and records it ("accepted 1 regression(s) in repo-hygiene"), and a later plain run exits 0 |

Limits on the sources: martinfowler.com and raft.github.io are blocked in this container, for both curl and WebFetch. The philosophy page's statements about Raft's joint consensus (section 6 of the paper), Paxos, SWIM, Parallel Change and RaftScope rest on the secondary sources recorded in [federation-evolution.md](../design/federation-evolution.md#sources), not on a fresh read of the originals. The page presents its organizational analogies as a design choice, not as findings about organizations.

The design doc's summary table still said 23 moves added errors. It now says 32, which matches §4.2.

An independent review checked the pages against `evolve.rs`, the tests, the presets and the Vue components. It ran its own driver on the settle-under-company move, and I checked its two main claims against the simulator's trace data:
- The usual move does report errors: `term.alias` at payments, consumer and the company. The pages and §4.2 had said "no error".
- The commit edits two manifests, payments' and the company's. "Four owners" in the pages and in §4.2 and P2 had no test behind it.

The review also corrected four descriptions:
- The `cel.field` case is a test, not a simulator preset.
- Peers learn their whole mutual-link component, not only their direct links.
- Three of the five peer properties run on one organization each.
- RaftScope shows elections and log replication, not membership changes.

The simulator's outline styles are now described with their ✓, ✗ and ⌀ marks, not by colour alone. All of these are fixed.
