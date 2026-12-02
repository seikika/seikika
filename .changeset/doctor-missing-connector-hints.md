---
"seikika": patch
"seikika-operator": patch
---

`seikika doctor` says how to get a missing built-in connector (`cargo build -p seikika-connector-<name>` in a Seikika checkout, otherwise a release or `SEIKIKA_CONNECTORS_DIR`) and prints the `--skip` list that lets other commands run without the missing connectors.
