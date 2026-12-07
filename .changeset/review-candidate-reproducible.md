---
"local-code-review": patch
---

`review.py candidate` prints the same commit for the same staged index and parent, whoever runs it and whenever. The candidate now has a fixed identity and dates and is never signed, so rerunning it checks that the staged change is still the one reviewed.
