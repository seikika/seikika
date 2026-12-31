---
"seikika": minor
---

Operations says when a portal has no rule for documentation or for tool panels, with a link to each guide. The MCP `panels` tool says how a portal gets them when an entity has none.

A tool panel says "nothing to show" only when a tool answered and it is true, also in the API and to agents.

A panel without lines says why, and what to correct: a wrong address, a refused or missing secret, a tool that cannot be reached, or a name that the tool does not know. The packages in `packages/tools` ask the tool one request that it always answers, so a wrong address is no longer taken for a missing name. For your own HTTP connector, set `probe`. The packages now need this release or a later one: an older program stops their connector with "unknown field `probe`". Operations lists the panels' failed reads for administrators, and no longer says that a connector which is read only on demand delivered nothing.
