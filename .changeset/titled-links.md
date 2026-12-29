---
"seikika": patch
---

`brokenLinks` also finds a missing file behind a Markdown link with a title (`[a](b.md "Title")`), with angle brackets around the target, or with spaces inside the parentheses. Up to now such links were skipped, so a repository can get new findings. Links to names with parentheses or percent escapes (`my%20page.md`) are no longer reported when the file exists.
