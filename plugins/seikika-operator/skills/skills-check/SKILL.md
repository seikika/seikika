---
name: skills-check
description: Checks one saved draft against a recipe's portal and returns rule evidence and open manual checks. Use when editing a page or reproducing an author's finding.
---

# Check a working draft

1. Run from the repository root with the connector binaries for the recipe's portal available.
2. Pass the entity ID from the generated skill, replacing the example path with the draft.
3. Inspect each nonpassing rule, its evidence and its fix. Save the edit and rerun. Exit 0 requires every rule to pass. Exit 1 means at least one did not pass. Exit 2 with JSON level `skipped` means the entity exists but the scorecard selector placed it outside scope. Read the selector and owner before changing the file. An unknown entity or unavailable connector also exits 2 and prints an error.
4. Open the guide sections in the manual review response. Run the examples and record results where the guide requires them. The exit code covers automated rules. For a rubric-bound recipe, read the separate `assessment` result. A fresh verdict records an existing review. A stale or missing review has no current verdict. Follow the brief command for an applicable entity, collect the required evidence and record the review separately.

```sh
seikika skills check .seikika/writing-skill.json site-page:npm/site/src/content/docs/agents/reads.md
```

On error, check that the entity ID belongs to the selected scorecard and that the portal’s connectors are available.
