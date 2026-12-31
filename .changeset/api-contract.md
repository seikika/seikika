---
"seikika": minor
---

The portal describes its public HTTP operations at `GET /v1/openapi.json`, and every `/v1` answer says in `x-seikika-audience` whether programs can build on it.

The `search` and `query` agent tools say when a list was cut, and take a `cursor` to go on. `query` takes a `limit`.

`initialize` on `/mcp` answers with a protocol version that the portal speaks. `/v1` and a path of another API version answer with a 404 problem and not with the portal's page.

In an entity's view, scorecard rules that you may not read stay one redaction marker. They came out as rules named after the marker's parts.

`GET /v1/runs` and the `list_runs` agent tool list runs oldest first, as documented. They came in the order of their random IDs.
