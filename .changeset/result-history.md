---
"seikika": minor
---

A portal with Postgres remembers what each entity scored, by day. Scorecard and campaign pages draw it over time, an entity's page lists what changed, and `GET /v1/scorecards/{name}/history`, `/v1/campaigns/{name}/history`, `/v1/entities/{id}/history` and the MCP tool `result_history` answer it. `history: {days: 400}` in the manifest sets how long results are kept; 0 records nothing.
