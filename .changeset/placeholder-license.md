---
"seikika": patch
---

`licenseHasContent` is false for a license file that is only a placeholder: a stray letter, a note such as "TODO: add a license", or the MIT template with `[year] [fullname]` still in it. Up to 0.20, any text that was not blank counted. A repository with such a file loses `has-license` in the starter portal until its terms are in the file.
