---
id: D01MAVGR827VKDRDBAX04BYE6CC
decided: 2026-12-27T10:31:00Z
---

# Name the groups that may read a restricted field, beside its facet

## Context and Problem Statement

This is operator work, top-down, about the box: who reads what a portal carries. It was decided in a coding session
and awaits the owner's review in the pull request.

**Problem.** A restricted field or scorecard part has one of two facets. `operator` admits portal administrators.
Any other name admits whoever holds `can_view_details`, which also opens every other owner-only field, the outcomes
of rules and the details of runs. A benchmark asked for something between them: let an on-call group read one
`operator` field. The only way was to make the group administrators, who then also read the operations view and the
connectors. The field came from an included package, so its facet could not be edited either.

Backstage has no restricted fields. Its policy allows, denies or filters whole entities, and names a group with
`user.info.ownershipEntityRefs.includes('group:default/oncall')`. An operator who moves such a rule has a group and
a thing it may read, and needs one place to write both.

## Decision Outcome

`authz.readers` lists grants. Each names groups, and the fields of kinds or the `summary` and `details` of
scorecards that their members may read:

```yaml
authz:
  readers:
    - groups: [group:oncall]
      fields: {Component: [apiSuppliers]}
      scorecards: {security: [details]}
```

| Question | Answer |
|---|---|
| Does a grant show an entity? | No. It opens a part of the entities that the person may already view |
| Who is a member? | Whoever the model says holds `member` on the group. A person who leaves loses the part with the next snapshot |
| What happens to everyone else? | Nothing. The facet stays, for its own readers |
| Where is it enforced? | Where facets are, in one function that every read asks. Lists, filters, search, counts, collections, campaigns, reports, MCP and surfaces follow |
| What does the redaction marker say? | That the portal names groups as readers, not which. The reader may not be allowed to see those groups |
| Which mistakes stop validation? | An unknown kind, field or scorecard, a part that is open to everyone, details without their restricted summary, and a shared scorecard whose inputs the group may not read |
| And a model without `member` on `group`? | The server refuses to start, because nobody would be in the group |

A shared policy digest covers the grants, so changing one is a policy change like any other.

## Considered Options

| Option | Why not |
|---|---|
| A facet with its own readers, `facet: suppliers` | A package sets the facets of its kinds, and the operator cannot edit them |
| A relation for each facet, `can_view_suppliers` | It needs a relation and tuples on every type, and one more check for each entity in each read. It remains the way to go when readers must differ by entity |
| Let the package take the facet as a parameter | Tool packages do this for panels. It works for one field at a time, where the author foresaw it |
| Grant people as well as groups | A list of names in a configuration file outlives the reason for it. Put the people in a group |

## Consequences

An operator opens one field without making anyone an administrator, and finds every such exception in one list.
A grant is as wide as what it names. The details of a scorecard quote the values its rules read, also of fields that
the group may not read by themselves. A field that lists entities, as `apiSuppliers` does, also lists those that the
reader may not view. Documents, panels and workloads keep only their facet. Rules that depend on the entity stay in
the model.

## Confirmation

[Named readers](../../crates/seikika-serve/tests/named_readers.rs) compares each answer of a portal with that of the
same portal without the grant: nobody else's changes, and the group's changes only by what it was granted.
The [Backstage surface](../../crates/seikika-surface-backstage/tests/catalog.rs) is held to the same.
[What was run](../research-log/2026-12-27-named-readers.md)

**Reopen** when an operator needs readers that differ by entity, or a grant for a document, panel or log.

## More Information

- [Backstage: writing a permission policy](https://backstage.io/docs/permissions/writing-a-policy), read 2026-12-27.
- [Authorization design §4.2](../authorization.md) described a relation for each facet. This replaces that sketch for
  readers named by group.
