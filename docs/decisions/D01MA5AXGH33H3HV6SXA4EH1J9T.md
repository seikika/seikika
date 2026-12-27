---
id: D01MA5AXGH33H3HV6SXA4EH1J9T
decided: 2026-12-18T19:43:58Z
---

# Keep dataset v1 readable across CLI upgrades

## Decision Outcome

Seikika release maintainers apply the [observation retirement policy](D01MA2HE135BKQ76GT8Q2Q7FKBG.md)
to the [public dataset](D01MA3Z6KGVYKDSGGEX0YFN07RV.md) introduced in 0.14.0.
Keep v1 readable throughout the supporting CLI major line, including 0.x.
Preserve meanings and defaults. Announce retirement at least two minor
releases ahead. Require an offline migration and verified rollback before
removal. A new required capability can still rule out an older reader.

## Decision Drivers

The [original trials](../research-log/2026-12-18-portable-datasets.md)
exercised independent code. A test with one binary in both roles can miss a
change that breaks the deployed reader. Check distinct historical and
candidate executables in the [release matrix](../../scripts/data_compat.py).
Preserve the original examples and test refusals as well as successful reads.

## Pros and Cons of the Options

Freezing local cache, worker and trust settings would bind independent data
producers to one execution environment. Keep those choices local. A reader
may require additional publisher proofs without changing dataset bytes.
The [controller](../design/dataset-trust.md) must approve each publisher
and component separately. No file grants permission to write inventory.

## More Information

Reopen the [maintenance decision](../design/data-maintenance.md) if a reader
loses original bytes, a historical fixture changes meaning, a rollback
weakens authorization or a producer needs a new mandatory interpretation.
