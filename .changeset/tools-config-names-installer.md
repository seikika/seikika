---
"seikika": patch
"seikika-operator": patch
---

`seikika tools config` without `--for` names the installer the repository already uses (from `mise.toml`, `.tool-versions` or `aqua.yaml`) and the command to run, instead of a bare usage error.
