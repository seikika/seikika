---
"seikika": patch
---

Language classification now uses `seikika-linguist` 0.2.0. `seikika-cli` and `seikika-languages` 0.10.0 to 0.12.1 are being yanked: they bundled `seikika-linguist` 0.1.1, whose `.gitattributes` matcher was translated from git's GPLv2 `wildmatch.c`. Upgrade to this release. `.gitattributes` is now matched by `gix-attributes`, so macros defined in the root `.gitattributes` (`[attr]vendor linguist-vendored`) now apply to linguist attributes, as they do in git.

Linguist's newer definitions add 20 language names, among them ARM Assembly, DAX, HLASM, Maple, PL/I and Vim9 Script. A `languages.registry` entry with one of these names no longer needs a `type`. An entry whose id matches one of them under another spelling now fails `seikika validate` with "would take Linguist's id": rename it to Linguist's name.
