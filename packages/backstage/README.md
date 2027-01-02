# Backstage

[Map a Backstage entity to a Seikika kind](https://seikika.com/packages/backstage/).

After an acquisition, each company can keep its Backstage deployment. The package maps their catalogs into Seikika kinds so you can apply one set of standards across the group. It reads only what
[`seikika-connector-backstage`](../../crates/seikika-connector-backstage/README.md) reads
through Backstage's Catalog REST API, and loads no Backstage code.
[Design](../../docs/design/backstage-compatibility.md)

Include the package once, and declare one entry of the `backstage` connector per deployment.
Declare them in precedence order: where two deployments describe the same thing, the first
declared wins. Each entry keeps its own snapshot and freshness, so a deployment that is down
goes stale on its own.

```yaml
include:
  - package: packages/backstage
    with:
      aliases:
        component:globex/shared-ui: component:acme/design-system
connectors:
  - name: acme
    package: builtin:backstage
    runtime: in-image
    config: {deployment: acme, url: "${env:ACME_BACKSTAGE_URL}", token: "${secret:acme-backstage-token}"}
    records: [backstage-api, backstage-component, backstage-domain, backstage-group,
              backstage-resource, backstage-system, backstage-user]
  - name: globex
    # … the same, for Globex's Backstage
```

No Backstage running? The `git-files` connector's `backstage` setting sends the same records from
`catalog-info.yaml` files ([example](../../examples/backstage-files/README.md)).

| Seikika kind | From | Id |
| --- | --- | --- |
| `Domain`, `System`, `Component`, `API`, `Resource` | `backstage-domain`, … | `<kind>:<deployment>/<name>`, with the namespace when it is not `default` |
| `Group` (reserved, bound) | `backstage-group` | `group:<deployment>/<name>`, with the namespace when it is not `default` |
| `User` (reserved, bound) | `backstage-user` | `user:<email>`, or `user:<deployment>/<name>` (with the namespace when it is not `default`) without one |

- Every kind has `title`, `description`, `links`, `owner` (a group or user id, from `ownedBy`), `tags`,
  `backstageRef` and `backstageLink`. Components and APIs add `type`, `lifecycle` and `system`;
  resources add `type`, `system` and `dependsOn`; a system adds `domain`; a domain adds `subdomainOf`; a component adds
  `subcomponentOf`, `dependsOn` and the
  `providesApi` and `consumesApi` relations, and an API lists its `providers` and `consumers`. Those two lists hold every component, so only an administrator reads them.
- Every kind keeps the whole descriptor. `annotations` has the annotations, and `backstage` has the
  rest of `metadata` and `spec`. `backstage.references` says how the descriptor spells its
  references, such as `name` or `kind:name`, and never what they name. `backstage.missing` names the
  APIs that a component uses or provides and that Backstage itself does not have. For groups all of it is under
  `backstage`. Annotations and labels of people stay out, because they often hold directory ids.
- On Components, Resources and APIs, `dependsOn` links to a Component, Resource, API or System.
  Open the target to see its dependents. The existing `dependsOn` field still contains the source
  IDs after alias resolution, including unresolved references. The graph includes resolved targets
  of the declared kinds. Check derive diagnostics for dangling or wrong-kind references.
- Groups have `description`, `email`, `links`, `parent`, `members` (logins) and `externalIds`; users have `name`, `email` and
  `externalIds`. The same person in two deployments is one user, a member of each team, and so are two accounts with one email in the same deployment.
- `githubIds` names the one connector entry whose `github.com/user-id` annotations become `github-node-id:`
  entries of a user's `externalIds`, which [sign-in with GitHub](../../docs/design/browser-sign-in.md)
  matches. It is empty by default, because whoever can edit a User there decides who signs in as them.
  Its people must come from GitHub.com, as GitHub Enterprise Server's ids can equal a stranger's.
  Name the entry you declare first: where two describe one person, the first one's list is kept.
- An API shows its definition as documentation, as the catalog serves it. TechDocs stay in the
  repositories: add a `git-files` connector entry with `splitKinds` and `documents` set to `true`
  and `document` among its `records`, then set `techdocs` to the deployment that catalogs them.
  [Design](../../docs/design/documents.md)
- The `kubernetes` of a Component or Resource holds the workload selection from its `backstage.io/kubernetes-*`
  annotations. With an entry of the `kubernetes` connector, its page shows those workloads to
  whoever may view it. Set `workloadsFacet` to `owner` or `operator` to show them to fewer people.
  Whoever edits a catalog file chooses what the annotations select. `workloadsNamespaces` fixes one
  namespace for each entity id in the portal, and an entity it leaves out shows none.
  `workloadsLogs` says who may also read their logs, and by default nobody can.
  [Design](../../docs/design/kubernetes-workloads.md)
- `aliases` is your reviewed table of what two deployments catalogued under different ids. The ids
  and references of domains, systems, components, APIs, resources and groups pass through it, so
  references to a merged entity follow it. People are merged by email instead.
- The package binds the reserved `Group` and `User` kinds. A portal that binds them itself can't
  include it.

The rules all repeat one CEL idiom for a reference:
`[ids].map(l, size(l) > 0 ? l[0] : null)[0]` takes the first id, where `ids` is
`record.relations.filter(r, r.type == '<type>').map(r, <target id>)` passed through the alias
table. Keep them alike when you change one.

The [test portal](tests/seikika.yaml) reads what the connector read from three catalogs a real
`@backstage/plugin-catalog-backend` 4.0.6 served, plus one hand-written user with an empty email, a hand-written description and links on one group
and three hand-written components with Kubernetes annotations;
run `seikika test packages/backstage/tests`.
The [three-company example](../../examples/backstage-federation/README.md) and
`scripts/backstage-acceptance.sh` read them live through the connector.

## Check an upgrade

Use Seikika 0.22.0 as the reference for this include.
Before changing the pin, compare `aliases` and merged catalog identifiers.
Treat a change in accepted values, defaults or result meaning as a migration.
Keep the prior pin until you update the portal and verify the same inputs on both versions.

Run `seikika test packages/backstage/tests` and inspect the 18 fixture checks.
This check covers Backstage Catalog REST API, fixture server 4.0.6. Verify other provider versions separately.
A stale deployment can hide a newer catalog change. Check the snapshot time for each deployment.
