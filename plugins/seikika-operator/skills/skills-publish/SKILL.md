---
name: skills-publish
description: Render and verify package-authored standards guidance for a consuming portal. Use when a scorecard provides guidance and the task needs a human reference, a task skill, or its JSON index.
---

# Publish a standard's guidance

Prerequisite. The local Seikika build must list `skills publish`, and the portal must resolve the package and its guide.

1. Work from the consumer checkout and choose its portal. Use the local scorecard name, including any name assigned by package parameters.
2. Run `seikika skills publish SCORECARD --portal PORTAL --format reference` with the selected values. Inspect the package source, owner, resolved rules, and verification procedure. Use `--format json` for machine lookup.
3. To install a copy for an agent, render with `--format skill` and save it as `SKILL.md` inside the corresponding skill directory. Compare it with `--format skill --check PATH` after a package or local policy change. Exit 1 means the installed file is missing or stale.
4. Before applying the guidance, follow the rendered preflight command. Supply a checkout-relative file path or the catalog ID specified by the guide. Check the scorecard's assignment state and the local verification commands. A broken package reference or missing scorecard exits 2. [Operator documentation](https://seikika.com/operators/compiled-skills/#publish-guidance-carried-by-a-package)

In the vendored receipt example, render the skill and check an installed copy.

```sh
seikika skills publish receipt-size --portal seikika.yaml --format skill
seikika skills publish receipt-size --portal seikika.yaml --format skill --check .agents/skills/receipt-size/SKILL.md
```
