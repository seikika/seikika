---
"seikika": patch
---

A portal that reads its Backstage catalog files for the first time shows every entry it can read, also while a file is broken or a `Location` names a missing one. It showed only the entries of that file's own repository. If the repaired file declares an entity that another repository has declared meanwhile, neither gets it. `welcome` tells a connector with `new` that the portal has never held a record of it.
