---
name: skills-publish
description: Render and verify package-authored standards guidance for a consuming portal. Use when a scorecard provides guidance and you need a human reference, a task skill, or its JSON index.
---

# Publish a standard's guidance

1. Work from the consumer checkout and choose its portal. Use the local scorecard name, including any name assigned by package parameters.
2. Run `seikika skills publish SCORECARD --portal PORTAL --format reference` with the selected values. Inspect the package source, owner, resolved rules, and verification procedure. Use `--format json` for machine lookup.
3. To install a copy for an agent, render with `--format skill` and save it as `SKILL.md` inside the corresponding skill directory. Compare it with `--format skill --check PATH` after a package or local policy change. Exit 1 means the installed file is missing or stale.
4. Before applying the guidance to a file, use `seikika skills preflight PATH --portal PORTAL`. Check the scorecard's assignment state and the local verification commands. A broken package reference or missing scorecard exits 2. [Operator documentation](https://seikika.com/operators/compiled-skills/#publish-guidance-carried-by-a-package)
