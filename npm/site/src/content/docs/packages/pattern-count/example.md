---
title: Worked example — Move a direct ORM call behind its helper
description: "A team has routed database access through a helper."
sidebar:
  label: Worked example
  order: 3
---

A team has routed database access through a helper. A reviewer wants to find callers that still use the ORM directly without flagging the helper’s own implementation.

## Replay the fixture

[Install Seikika 0.17.0](/start/versions/#build-a-tagged-example) and run these commands from the root of a clone of the [v0.17.0 source](https://github.com/seikika/seikika/tree/v0.17.0). The first command checks the fixture assertions. The second builds a report from the same records.

```sh
seikika test packages/pattern-count/tests
seikika report packages/pattern-count/tests --fixtures -o html --out report.html
```

## Inspect the result

Open the generated report in a browser and find `person-orm:app/api/team.py` in the catalog. The fixture matches lines 10 and 42 in app/api/team.py. The clean caller has no matches, and app/models/util.py is explicitly exempt.

![The rule identifies two matches in the caller, on lines 10 and 42.](/packages/screens/pattern-count.png)

Inspect those two calls, move them behind the routed helper, then rerun the check to see the count fall.

[Package overview](/packages/pattern-count/) · [Parameter reference](/packages/pattern-count/reference/) · [Fixture and assertions](https://github.com/seikika/seikika/tree/v0.17.0/packages/pattern-count/tests)
