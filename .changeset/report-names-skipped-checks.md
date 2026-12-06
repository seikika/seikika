---
"seikika": minor
---

`seikika report --baseline` names each connector `--skip` left out that scorecard rules read, with how many rule outcomes that leaves unknown and in which scorecards (`not checked: --skip github-actions leaves 108 rule outcome(s) unknown in maintainer-ci-reliability, maintainer-ci-speed`). A gate skips them on purpose; a health review that copies the gate's flags now sees what it did not check.
