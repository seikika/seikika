---
"seikika": patch
---

When the GitLab connector refreshes a single project or group, it reports only what a full read would. An archived project, or a project or group outside the configured group, is reported as not found. Capital letters in the configured `group` no longer matter.
