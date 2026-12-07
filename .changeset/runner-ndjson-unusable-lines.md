---
"seikika": patch
---

The `runner` connector's `ndjson` jobs now fail on a line that cannot be a connector message, a JSON line with no `type` or a `record` without `kind` or `externalId`, and name the first such line. They used to drop it without a word, so a job that printed the wrong shape read as a job with nothing to report and every rule over its records passed.
