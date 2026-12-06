---
name: review-plan
description: Read and summarise `seikika plan` output for a portal change. Covers entities added or removed, field changes, score deltas, the authorization tuples gained and lost, and action and MCP tool changes. Use before opening or reviewing a Seikika portal pull request.
metadata:
  status: pre-release
---

# Review a plan

Summarise these, in this order, for the PR description:

1. **Access lost:** from the **Access** section, each principal that loses a tuple, and the owner of
   the object who should confirm it. Lead with this when it isn't empty.
2. **Access gained:** who gains which relation on what.
3. **Scorecards:** from the **Scorecards** section, entities changing level and the rules behind each
   change.
4. **Catalog:** entities added or removed, and the **Fields** section.
5. **Agent surface:** actions, action options and MCP tools added or removed, from the counts table.

In a Seikika source checkout, use the same reference manifest as the base for
a local comparison with no changes; the result says "No changes":

```sh
seikika plan examples/reference-portal --base examples/reference-portal/seikika.yaml
```

The plan prints no gates, declassifications or notification estimates yet. Don't invent those
sections. Never approve a loss of access on the owner's behalf. Explain it, and name who can.
