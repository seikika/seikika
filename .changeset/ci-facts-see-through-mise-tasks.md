---
"seikika": patch
---

The maintainer connector's `exercised-in-ci` facts and the workspace connector's `notInCi` facts now see through `mise run TASK` in a workflow to the task's `run` body in `mise.toml`, so a check moved behind a task still counts as run by CI. `seikika_connect::facts::tasks` reads those bodies without mise installed.
