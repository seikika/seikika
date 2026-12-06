---
date: 2026-11-20
commit: e9f49a3cc5
---

# Reference portal manifest and messages against the schemas

**Checked:** Reference portal: `seikika.yaml` + 40 connector/executor messages against the JSON Schemas (`examples/reference-portal/tools/validate.py`, jsonschema 4.26, Draft 2020-12)

0 errors; negative cases (an action with neither `expect` nor `unverified`, an `enum` field without `values`, an unknown source id, a `refresh` command without a scope) are all rejected
