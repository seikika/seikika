---
"seikika": patch
---

A refresh that a connector calls `succeeded` without answering for every record that it was asked for now ends as `partial`, and `seikika refresh` fails. Before, it said `no field changed`. A connector answers with the record, a deletion or `not_found`. `seikika connector test` checks this.
