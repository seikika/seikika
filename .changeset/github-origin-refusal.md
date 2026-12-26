---
"seikika": patch
---

When GitHub's API refuses a dataset's artifact download, the error now gives the HTTP status it reports and says whether the cause was a rate limit, the token's access, a missing artifact or an expired one. It said only `dataset adapter failed` before.
