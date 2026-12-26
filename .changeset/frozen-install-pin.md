---
"seikika": patch
---

When `seikika install --frozen` finds a package or connector that `seikika.lock` doesn't pin, the error now says how to pin it: run `seikika install` without `--frozen`, then commit the lockfile.
