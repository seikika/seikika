---
title: Let a group read a restricted field
description: Open one restricted field, or one scorecard's details, to a group without making its members administrators.
availability:
  requires: [named-readers]
---

A field with a `facet` is restricted. Its own facet decides who reads it: portal administrators for `operator`, and an entity's owners and administrators for any other name except `public`. Name a group as a reader when someone else needs one of these fields, such as an on-call group.

You need a portal with an [authorization model](/operators/access/#configure-permissions) in which groups have a `member` relation.

## Name the group

Add `readers` to `authz` in `seikika.yaml`:

```yaml
authz:
  model: authz/model.fga
  tuples: [] # keep your own
  readers:
    - groups: [group:oncall]
      fields:
        Component: [apiSuppliers]
      scorecards:
        security: [details]
```

| Key | Names |
|---|---|
| `groups` | The groups' catalog IDs. Your model decides who is a member, and that can include members of nested groups |
| `fields` | Field names, by kind. The kind can come from a package. Write a field that an extension added as `namespace.field` |
| `scorecards` | `summary` for the level, or `details` for the outcome and evidence of each rule |

Run `seikika validate`. It reports a name that does not exist, and a part that is not restricted. Then [roll out the policy](/operators/access/#roll-out-a-shared-policy-on-postgres) as you would any other change to permissions.

## Check what each person reads

Read one entity as three people: a member of the group, someone outside it, and an administrator.

```bash
seikika get component:acme/payments --url "$PORTAL_URL" --token "$MEMBER_TOKEN"
```

1. The member sees the field's value. Every other restricted field still says `hidden`.
2. The person outside the group sees `hidden` for this field too.
3. The member gets HTTP 403 from `/v1/connectors`, which is for administrators.

Search, filters, counts and the Backstage API follow the same rule, so a member can also find entities by this field.

## Know what a grant opens

- **It never shows an entity.** A member reads the field only on entities they may already view. To show more entities, change `can_view` in the model.
- **Details quote other fields.** The evidence of a scorecard's rules can contain a value that the group may not read by itself. Read the rules before you open their details.
- **A list can name hidden entities.** `apiSuppliers` lists components, also those that a member may not view.
- **It ends with the membership.** When someone leaves the group, they lose the field with the next catalog update.
- **It stays with the group's ID.** Removing the group, or giving it another ID, ends the access. If another group later takes the same catalog ID, its members can read the field. Remove the ID from `readers` when you remove the group.
- **It is mentioned to others.** Someone who may view the entity but not the field is told that groups were named as readers. They don't see which groups.

A grant applies to every entity of the kind. When the readers must differ from one entity to the next, use a field that owners read and change `can_view_details` in the model. That relation opens every owner-only field and all rule outcomes of the entity.
