---
"seikika": patch
---

A portal goes on in more situations:

- When an instance stops in the middle of a database transaction, PostgreSQL ends the transaction after 10 seconds, and another instance takes over. Before, the other instance waited for as long as the first one stood still. A shorter `idle_in_transaction_session_timeout` that you set stays.
- Without PostgreSQL, one name that OpenFGA cannot hold, such as `owner: Team Payments`, no longer stops every read. The portal leaves that permission out and logs it. If the access model excludes people with `but not`, the portal still stops, because a missing permission could then give access.
- A read that takes longer than the time between two catalog changes now ends with HTTP 503 after three tries. `GET /v1/commands/{id}?wait=` is not repeated when the catalog changes.
- A client that takes nothing of its answer for 60 seconds is disconnected.
- Long documentation pages take less memory while the portal prepares the search.
- An action form keeps what you filled in, and the answer to a request that is on its way, when new portal data arrives.
- The Rust connector library's `push` sends a large batch in several requests, so it no longer goes over the portal's size limit.
- Removing old history no longer holds up new data, and it finishes when the database limits how long a statement may take.
