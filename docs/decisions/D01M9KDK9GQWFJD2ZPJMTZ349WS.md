---
id: D01M9KDK9GQWFJD2ZPJMTZ349WS
decided: 2026-12-11T20:44:29Z
---

# Read checkout declarations directly and deprecate tools find

## Decision Outcome

Checkout overview reads GitHub Actions `run` and `uses` entries and npm scripts
as source references. It samples those references in source order without
depending on tool recognition. The total counts every parsed reference.
Configuration references still cite recognized configuration paths and sections.

Overview JSON v3 exposes `sourceReferences`, `sourceReferenceCount`, and
`referenceSampleLimit`. Each source reference includes its kind, path, JSON
Pointer and literal value or preview. A source reference establishes a
declaration. An attached check-run receipt supports an execution result.

`seikika tools find` is deprecated. Its stderr notice preserves JSON on stdout.
It reports explicit portal pins and detected source references. The former
`in box` inference from connector packages and config strings is removed.
Runner declarations remain available to legacy callers.

## More Information

[Repository evidence decision](D01M9KCN6THBGZ755SK39TT3XXT.md) ·
[Overview skill](https://github.com/seikika/seikika/blob/ea86fc8e/plugins/seikika-operator/skills/tools-overview/SKILL.md) ·
[Legacy tool discovery](../design/finding-tools.md)
