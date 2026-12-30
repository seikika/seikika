---
"seikika": patch
---

A refresh that a connector calls `succeeded` without answering for every record that it was asked for now ends as `partial`, or as `failed` if it answered for none, and `seikika refresh` fails. Before, it said `no field changed` and passed. A connector answers with the record, a deletion or `not_found`.
