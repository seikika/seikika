---
"seikika-connector": minor
"@seikika/connector": minor
---

A connector can report that its source deleted an item. Yield `DELETED` (Python) or `deleted` (JavaScript) instead of the item's data, or return it from the lookup, and the portal removes the record at once. The Go library has `connector.Deleted`.

A command whose deadline has passed now ends as `cancelled` with the code `deadline_exceeded`, as the protocol says, instead of `failed` with `deadline`. The portal then shows it as timed out.
