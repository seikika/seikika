---
title: Move a Backstage permission policy
description: Translate the rules in a Backstage permission policy to a Seikika authorization model and test them.
availability:
  requires: [browser-sign-in]
---

Start with a request your Backstage policy allows and another it denies. Can the same people still do the same things after the move?

A Backstage policy returns an approval, a denial or a condition from a TypeScript function. In Seikika you express permissions in an [OpenFGA model](https://openfga.dev/docs/concepts) and the portal derives relationships from the catalog. Use the mapping below to identify decisions you can reproduce and the ones that need a different policy.

The mapping describes the permission framework in Backstage 1.58. The [complete example](https://github.com/seikika/seikika/tree/main/examples/backstage-permissions) moves one policy, with its tests.

## Decide what people see by default

Read this before you copy any rule. Backstage and Seikika treat what you leave out differently.

| Situation | Backstage | Seikika |
|---|---|---|
| Your policy or model does not mention something | Whatever your policy function returns last | A kind without a type in the model is **visible to everyone who is signed in** |
| A person belongs to a team inside another team | The default sign-in resolvers count direct memberships only | Members of a team also count as members of its parent teams |
| Someone asks for an entity they may not see | The catalog omits it | The portal gives the same answer as for an entity that does not exist |

If your Backstage policy ends in `DENY`, add a type with a `can_view` relation for every kind in your portal. If you rely on direct membership, check which people gain access through parent teams.

## Translate catalog rules

| Backstage rule | Seikika form |
|---|---|
| `isEntityOwner` on `catalog.entity.read` | `define can_view: owner`, with an `owner` relationship derived from the entity's `owner` field |
| `isEntityKind` | A type for that kind in the model |
| `hasMetadata`, `hasSpec`, `hasLabel`, `hasAnnotation` | A condition in the `authz.tuples` expression for the kind. The Backstage package imports tags. Map any other field you test before you use it |
| `anyOf` | `or` in the model |
| `allOf` | `and` in the model, or both conditions in one expression |
| `not` | Grant access to the entities that qualify. A relationship that takes access away fails open when its data is missing |
| `user.info.ownershipEntityRefs.includes('group:default/oncall')` on `catalog.entity.read` | `define can_view: ... or reader from portal`, with `reader` held by the group. To open only [one restricted field](/operators/restricted-fields/), name the group as its reader instead, from release 0.21 |
| Allow everything for an administrator group | An `admin` relation on the portal, held by `group:NAME#member` |

This example hides components tagged `restricted` from everyone except their owners and administrators. The relationship exists only for components without the tag:

```yaml
- kind: Component
  emit: >-
    'restricted' in entity.tags ? [] :
    [{'user': 'portal:acme', 'relation': 'open_to', 'object': entity.id}]
```

```text
define can_view: viewer from open_to or owner or admin from portal
```

The Backstage package imports one owner for each entity. If a policy relies on several `ownedBy` relations, map the others yourself.

## Translate the other permissions

| Backstage permission | Seikika form |
|---|---|
| `catalog.entity.refresh` | A `can_refresh` relation. Without one, anyone who can see the entity can refresh it |
| `scaffolder.task.create`, `scaffolder.action.execute` | The `permission` of each [self-service action](/operators/actions/), checked on the entity it runs on |
| A condition on a scaffolder action's input | The action's `approval` or `preconditions`, which can read its inputs |
| A policy for template parameters or steps by tag | Two actions with different permissions |
| `scaffolder.task.read` | Fixed: people see a run if they started it or can see its entity |
| `scaffolder.task.cancel` | Fixed: the person who started a run and administrators can cancel it |
| `catalog.entity.create`, `catalog.entity.delete`, `catalog.location.*` | None. Entities follow their sources, so repository permissions decide who adds or removes them |
| Roles in the community RBAC plugin | Groups in the catalog, or fixed relationships under `authz.tuples` |
| Guest access | Off. In `cloudflare-access` mode, `SEIKIKA_PUBLIC_REPOSITORIES` can show the repositories you name to visitors who have not signed in. Other modes have no guest access. Publish a [static report](/operators/publish/) for readers who do not sign in |

## Test the result

Run the example from a [Seikika source checkout](/start/install/#build-from-source). OpenFGA must be on your `PATH`, or set `SEIKIKA_OPENFGA_BIN` to its path.

```bash
seikika test examples/backstage-permissions
```

The command checks the model file with 25 decisions, including people who must be refused. A changed rule prints the decision that no longer matches and exits with a nonzero status.

For your own policy:

1. Copy `authz/model.fga`, `authz/model.fga.yaml`, and the `authz` section of `seikika.yaml` from the example.
2. For each rule in your Backstage policy, write one check for a person it allows and one for a person it refuses.
3. Run `seikika test` on your portal until every check passes.
4. Serve the portal. As a person without access, open a restricted entity by its address and search for its name. Neither should show it.

Next, [connect your identity provider](/operators/browser-sign-in/) so people reach these rules with their own identity.
