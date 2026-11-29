---
name: skills-compile
description: Compiles an owner-reviewed guide and scorecard into a portable task skill. Use when installing a recipe or checking a generated SKILL.md for drift.
---

# Compile a task skill

1. Work from the consuming checkout root. Inspect its recipe, trusted portal and guide. Each selected heading must appear once at level two.
2. Preview with `seikika skills compile .seikika/writing-skill.json`. Install into a directory you control with `--out-dir .agents/skills`. The named skill file is replaced on regeneration.
3. Run the comparison after source edits:

```sh
seikika skills compile .seikika/writing-skill.json --check .agents/skills/write-seikika-docs/SKILL.md
```

On error, compare the recipe headings to the owner’s guide and confirm the installed filename. Exit 0 means the installed bytes match. Exit 1 means missing or stale output. Exit 2 means the recipe, destination or sources need attention. Review the generated change before distributing the skill.

If the recipe names a `rubric`, use one for the scorecard’s entity kind. The generated skill includes the criteria, rubric digest and command for the current assessment brief. Changing the criteria requires regeneration.

Set `preflightPortal` when the consumer runs CI on a broader portal than the recipe uses for its draft check. The generated skill queries that portal before editing.
