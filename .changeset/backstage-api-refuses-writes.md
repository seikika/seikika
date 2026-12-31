---
"seikika": patch
---

The Backstage API answers every write with HTTP 501 and a reason. Before, a write to a path that can be read, such as `DELETE /entities/by-uid/…`, got an empty HTTP 405.
