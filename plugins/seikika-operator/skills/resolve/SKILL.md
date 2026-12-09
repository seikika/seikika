---
name: resolve
description: >-
  Says what a file is, which units own it and which tools and standards check it, from the portal's languages section alone. Use before editing or creating a file, to know which checks to run on it.
---

# seikika resolve

As a maintainer about to change a file, learn what governs it before you write, so you run the checks the portal expects instead of guessing. [Project charter](https://seikika.com/philosophy/)

1. Pass the paths you will change, new ones included, and the portal with `--portal`.
2. Read each path's `language`, `status` and `units`. `unprofiled`, `ambiguous` or `unknown` means no profile governs the file yet: say so in your handoff.
3. Run every check whose `measured` is `now` on the file; the others come from the last full run, so run them through the unit's own command before you finish.
4. Follow the `skill` and the `checklists` it names.

```
seikika resolve crates/seikika-cli/src/main.rs --portal .seikika
```

Do not edit the `languages:` section to make a file pass. If it fails, the path is a directory or outside the portal's checkout: `languages.root` if set, else the git toplevel; outside git, the directory a portal named `.seikika` sits in, else the portal's own directory.
