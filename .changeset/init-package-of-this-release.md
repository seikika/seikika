---
"seikika": patch
---

`seikika init --from-catalog` includes the Backstage package of its own release. It named the package of 0.17.0, which has no `techdocs` parameter and no `annotations`, so documentation pages and tool panels could not be added to the new portal.

The Git files connector now logs why it keeps the groups and users it had, for example when two files declare the same person. Before, only an administrator's `GET /v1/connectors` showed the reason, while someone who had been removed from a team kept their access.
