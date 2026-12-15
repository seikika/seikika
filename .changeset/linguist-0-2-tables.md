---
"seikika": patch
---

Language classification uses Linguist's definitions as upstream `linguist` 0.2 compiles them in. They add 20 language names, among them ARM Assembly, DAX, HLASM, Maple, PL/I and Vim9 Script. A `languages.registry` entry with one of these names no longer needs a `type`. An entry whose id matches one of them under another spelling now fails `seikika validate` with "would take Linguist's id": rename it to Linguist's name.
