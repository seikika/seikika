---
"seikika": patch
---

`seikika report -o standard` writes STANDARD.md from the manifest alone, without running the portal's connectors or its gate, so it takes under a second instead of a full report run. Its output is unchanged. It now refuses the gate and page flags (`--against`, `--update`, `--ci`, `--fail-on-unknown`, `--accept`, `--verdict`, `--html`) instead of acting on them.
