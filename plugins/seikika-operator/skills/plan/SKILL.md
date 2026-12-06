---
name: plan
description: >-
  Diffs two recomputes of one portal, before and after a manifest change. Use when preparing a portal pull request, and before asking for review of that change.
---

# seikika plan

1. Write the base revision's manifest into the portal directory, so its `include` paths resolve:
   `git show main:seikika.yaml > seikika.base.yaml`. Point `--base` at it. The path argument is the
   changed portal. Delete the base file afterwards.
2. Read the Markdown: a count of each kind of change (entities, fields, scorecard levels, tuples
   gained and lost, actions, action options and MCP tools), then the **Scorecards**, **Fields** and
   **Access** sections for whatever changed. `--format json` gives the same diff as data.
3. Leave the plan in the pull request, and name the principals in the Access section who lose access.

```
seikika plan examples/reference-portal --base examples/reference-portal/seikika.yaml
```

Do not drop --base. Without the before manifest the diff is not a plan. Gates that stop a plan and
declassification lists are designed but not built yet: say what changed, don't report a gate.
