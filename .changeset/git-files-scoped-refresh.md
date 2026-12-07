---
"seikika": patch
---

A scoped refresh of the `git-files` connector emits only the external ids it was asked for. Before, with `splitKinds: true`, refreshing one document such as `#component:alpha` also emitted every other document of that kind in the same file, and a refresh of an id with an unexpected `#` fragment emitted the file's own record instead of reporting the id not found.
