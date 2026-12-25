---
"seikika": minor
"backstage": minor
---

A portal can show component documentation and API definitions, and search both.

- `kinds[].documents[]` attaches Markdown pages, OpenAPI definitions, text and images to an entity. Readers need the entity's permission and, when set, the rule's facet.
- The git-files connector's `documents: true` reads an existing Backstage TechDocs folder and API `spec.definition` files. MkDocs does not run.
- The portal has a Documentation page, API reference pages, and pages and operations in search. `GET /v1/docs`, `/v1/entities/{id}/docs` and `/v1/search` serve them.
- The Backstage package shows each API's definition. Its `techdocs` parameter adds TechDocs from a git-files connector.
