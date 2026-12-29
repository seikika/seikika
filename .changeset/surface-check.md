---
"seikika": patch
---

`seikika connector test --all` also starts each surface of the portal with its `config` and reports what the program says when it refuses it. Until now a misspelled key showed only in the log of a running portal, and the Port surface did not name the key. `seikika doctor` looks for a surface's program where `seikika serve` does, relative to the file that declares it.
