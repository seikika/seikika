---
"seikika": patch
---

Sign-in by email no longer refuses a person whose identity provider returns their email in another case than the catalog. Uppercase and lowercase ASCII letters now count as the same, and `/v1/me` and decision records use the catalog's spelling. If two catalog users have emails that differ only in case, each still needs the exact spelling.
