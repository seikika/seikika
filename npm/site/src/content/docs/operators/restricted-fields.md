---
title: Let a group read a restricted field
description: Open one restricted field, or one scorecard's details, to a group without making its members administrators.
availability:
  requires: [named-readers]
---

The engineer on call can see the payments service in the catalog. When they look up which components supply the APIs it uses, the catalog shows `hidden`.

You can give the on-call group access to that list without making anyone an administrator. First, should the group see it for payments alone or for every component they can view?

Naming the group as a reader of `apiSuppliers` shares the list for **every component each member can already view**. If you only want to share it for payments, [review your options for individual components](#know-what-a-grant-opens).

## Check who already has access

A field's **facet** determines who can read it by default.

| Facet | Who can read the field |
|---|---|
| `public` | Anyone who can view the entity |
| `operator` | Portal administrators |
| Other restricted facets | Entity owners and portal administrators |

You need a portal with an [authorization model](/operators/access/#configure-permissions) in which groups have a `member` relation.

## Name the group

Add `readers` to `authz` in `seikika.yaml`. This example also lets the group see the evidence behind the security scorecard. Omit the `scorecards` entry if the group only needs the field. Rule evidence can include values from other restricted fields.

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

Choose a component that all three people can view. Compare what a group member, someone outside the group and an administrator can read. For the first two checks, choose people without administrator access, ownership or other grants to the field.

```bash
seikika get component:acme/payments --url "$PORTAL_URL" --token "$MEMBER_TOKEN"
```

1. The member sees the field's value. Other restricted fields that the member cannot read still show `hidden`.
2. The person outside the group sees `hidden` for this field too.
3. The administrator can read the field.

To check that the member still cannot list connectors, request `/v1/connectors` as the member. Expect HTTP 403.

Search, filters, counts and the Backstage API follow the same rule, so a member can also find entities by this field.

## Know what a grant opens

- **It never shows an entity.** A member reads the field only on entities they may already view. To show more entities, change `can_view` in the model.
- **Details quote other fields.** The evidence of a scorecard's rules can contain a value that the group may not read by itself. Read the rules before you open their details.
- **A list can name hidden entities.** `apiSuppliers` lists components, also those that a member may not view.
- **It ends with the membership.** When someone leaves the group, they lose the field with the next catalog update.
- **It stays with the group's ID.** Removing the group, or giving it another ID, ends the access. If another group later takes the same catalog ID, its members can read the field. Remove the ID from `readers` when you remove the group.
- **It is mentioned to others.** Someone who may view the entity but not the field is told that groups were named as readers. They don't see which groups.

A grant applies to every entity of the kind. When the readers must differ from one entity to the next, use a field that owners read and change `can_view_details` in the model. That relation opens every owner-only field and all rule outcomes of the entity.
