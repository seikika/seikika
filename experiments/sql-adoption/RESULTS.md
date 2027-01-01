# Calibration on 2026-12-31

The [study](README.md) is designed. No independent participant has run
it. These measurements test the grader and do not support a claim about
authoring speed or ease of use.

I regenerated the NUL-delimited paths at the three [pinned commits](../../.seikika/benchmarks/sql-adoption.yaml)
with Git, compared each byte with the earlier local inventory, then ran
the [SQL control](control.yaml) and [Node control](control.mjs) through
[grade.mjs](grade.mjs). Node 24.22.3 and the Linux debug CLI ran the
same eleven cases per control and fork. Only the paths came from these
repositories. Observations are synthetic.

| Fixture | Paths | SQL correct | Node correct |
| --- | ---: | ---: | ---: |
| valtio | 191 | 11 | 11 |
| dependabot-proxy | 1,418 | 11 | 11 |
| graphify | 178 | 11 | 11 |

The grader checked each valid result again with both source files and
definitions removed. The following mutations produced the same results
on all three path sets.

- Replacing both left joins with inner joins retained all eleven correct
  decisions. Scope restores omitted rows as unknown. The grader permits
  any correct implementation of the decision contract.
- Replacing both projections with `coalesce(o.review,1)` and
  `coalesce(o.build,1)` lost the inventory, absent, null and changed cases.
- Removing the Node incomplete flag guard lost the partial case.
- Forcing a zero exit after emitting Node decisions lost the inventory,
  failed, absent, null, changed and empty cases.

Review saved inputs in addition to the score. The harness verifies replay
behavior. A submission could retain only the answers or recognize a known
test case. Use an independent judge and isolated, fresh sessions.
