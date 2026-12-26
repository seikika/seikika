---
availability:
  requires: [backstage-federation]
title: Move from Backstage to Seikika
description: Import a Backstage catalog, check what arrived, rebuild sign-in and permissions, and move clients before you turn anything off.
sidebar:
  order: 14
---

This guide is for a platform engineer who runs one Backstage deployment and wants Seikika to serve its catalog. You run both products side by side, compare them, and move readers when the comparison is clean. Backstage stays the source of the catalog until the last section, so you can stop at any step.

To see the whole move as a sequence first, open [How Seikika works and how you switch](/operators/how-it-works/).

To read several Backstage deployments into one portal, use the [Backstage package](/packages/backstage/) instead. To decide whether to move at all, read [Seikika vs Backstage](/compare/backstage/).

## Check what carries over

Read this table before you start. If your teams depend on a row marked **No**, plan its replacement first or keep Backstage for it.

| In Backstage | Carries over | What happens |
|---|---|---|
| Components, APIs, resources | Yes | Each becomes an entity with its title, description, owner, tags, type, system and relations. Components and APIs keep their lifecycle. |
| Systems and domains | Yes, without `spec.type` | Title, description, owner and tags arrive, and a system keeps its domain. |
| Groups and users | Yes | Names, hierarchy and membership arrive, and so do a group's description, email and links. A profile picture does not. |
| Annotations, links, labels, API definitions, other `spec` fields | If you ask for them | The package skips them. [Step 4](#4-keep-the-fields-your-teams-use) adds them as fields of your own. |
| Entity references in the `default` namespace | Yes | `component:default/checkout` keeps that ID. Users change, because Seikika identifies a person by email. |
| Entity references in other namespaces | Changed | `component:payments/ledger` becomes `component:default/payments/ledger`. The Backstage-compatible API serves it as `component:default-payments/ledger`. |
| Relations to an entity that is not in the catalog | No | Seikika drops the relation and prints a warning. An `owner` that names a missing group stays as text, without an `ownedBy` relation. |
| Domains inside domains (`subdomainOf`) | No | Both domains arrive without the link between them. |
| Custom entity kinds | If you map them | The connector can read them. You write the kind and its mapping. |
| Permission policy | No | Backstage policies are TypeScript. You rewrite the decisions as an authorization model in [step 5](#5-rewrite-the-permission-policy). The Next edition [translates common rules](https://seikika.com/next/operators/backstage-permissions/). |
| Sign-in providers and resolvers | No | The latest release has no sign-in page, so you put a proxy in front of it in [step 6](#6-replace-sign-in). The Next edition can [sign people in](https://seikika.com/next/operators/browser-sign-in/) with one OpenID Connect provider. |
| Kubernetes plugin | Only in the Next edition | A component [shows its workloads](https://seikika.com/next/operators/kubernetes/) from the same annotations, with events and current CPU and memory use. Logs are off until you [allow them](https://seikika.com/next/operators/kubernetes/#let-people-read-logs). There is no shell. |
| Software Templates and their run history | No | Rebuild each template you still need as a [self-service action](/operators/actions/). The Next edition can [create a repository from a template](https://seikika.com/next/operators/create-service/) on GitHub. |
| TechDocs | Only in the Next edition | It [shows TechDocs folders](https://seikika.com/next/operators/documentation/) from your repositories without a build. MkDocs plugins and themes do not run. With the latest release, publish the sites elsewhere and keep the link. |
| Frontend and backend plugins | No | Seikika loads no Backstage plugins. The Next edition [shows twelve tools and a tech radar](https://seikika.com/next/operators/tool-panels/) mostly from the annotations their plugins read. Check the [connector directory](/connectors/) for the data each one showed. |
| Registering an entity from the portal | No | The catalog is read-only through Seikika. People change the source files. |
| Search across docs | Only in the Next edition | The latest release searches entity names and titles. |
| Notifications | Only in the Next edition | Everyone gets [an inbox](https://seikika.com/next/operators/notifications/) for approvals, run results and messages from connectors. Messages in Backstage stay there. |
| Stars, user settings | No | Seikika has no equivalent. |

## Before you start

You need:

- a Backstage backend that serves `/api/catalog/entities/by-query`, and permission to change its `app-config.yaml`
- Bash, `curl`, `jq`, and a machine that can reach the backend
- Seikika's CLI and these programs from the same release, on your `PATH`: `seikika-connector-assessments`, `seikika-connector-runner`, `seikika-connector-backstage` and `seikika-surface-backstage` ([installation](/start/install/#install-a-connector))
- for step 5, the [OpenFGA server](https://github.com/openfga/openfga/releases/tag/v1.22.1), which Seikika starts to answer permission checks

## 1. Give Seikika a read-only token

Generate a token and keep it in your secret store:

```sh
openssl rand -hex 24
```

Add an external access entry to Backstage's `app-config.yaml`, then restart the backend with `SEIKIKA_CATALOG_TOKEN` set to the token:

```yaml
backend:
  auth:
    externalAccess:
      - type: static
        options:
          token: ${SEIKIKA_CATALOG_TOKEN}
          subject: seikika-catalog
        accessRestrictions:
          - plugin: catalog
```

In the terminal you use for this guide, set the backend's address and the same token. Then count the entities by kind:

```sh
export BACKSTAGE_URL=http://127.0.0.1:7007
export SEIKIKA_SECRET_BACKSTAGE_TOKEN=paste-the-token-here
curl -s -H "Authorization: Bearer $SEIKIKA_SECRET_BACKSTAGE_TOKEN" \
  "$BACKSTAGE_URL/api/catalog/entity-facets?facet=kind" | jq -c '.facets.kind[]'
```

You see one line per kind, such as `{"value":"Component","count":260}`. If `jq` reports `Cannot iterate over null`, Backstage refused the token, so check its value and that the backend restarted. If nothing is printed, the token is valid but your permission policy hides the catalog from it. [Token troubleshooting](/connectors/backstage/reference/#reads-and-failures)

## 2. Create the portal

Create a directory named `portal` and save this file in it as `seikika.yaml`. Replace `acme`, the title, the owner and `uiUrl` with your own values. The owner is the group that runs the portal.

```yaml
apiVersion: seikika.com/v1alpha1

portal:
  name: acme
  title: Acme developer portal
  owner: group:default/platform
  seikika: "0.17"

include:
  - package: github:seikika/seikika/packages/backstage@v0.17.0

connectors:
  - name: backstage
    package: builtin:backstage
    runtime: in-image
    config:
      deployment: default
      url: ${env:BACKSTAGE_URL}
      token: ${secret:backstage-token}
      uiUrl: https://backstage.acme.example
    records:
      - backstage-api
      - backstage-component
      - backstage-domain
      - backstage-group
      - backstage-resource
      - backstage-system
      - backstage-user
    freshness:
      backstage-api: 5m
      backstage-component: 5m
      backstage-domain: 5m
      backstage-group: 5m
      backstage-resource: 5m
      backstage-system: 5m
      backstage-user: 5m

surfaces:
  - name: backstage
    package: builtin:backstage
    config: {origin: acme}
```

Keep `deployment: default`. Seikika puts that word in front of every name, so an entity from Backstage's `default` namespace keeps its Backstage reference. The `surfaces` entry serves the result through [Backstage's own catalog API](/connectors/backstage/surface/), which you use to compare the two and later to move clients.

`freshness` tells the running portal how often to read each kind again. Without it, Seikika reads Backstage once, when it starts, and later changes never appear. If Backstage is down when Seikika starts, the catalog stays empty although `/readyz` reports ready. The latest release then needs a restart once Backstage answers. The Next edition tries again by itself, after 10 seconds at first and at least every 10 minutes.

Fetch the package, check the manifest and start the portal:

```sh
seikika install portal
seikika validate portal
seikika doctor portal
seikika serve portal
```

`install` writes `seikika.lock`, which pins the package. Commit it with the manifest. `validate` prints `0 error(s)`, and `doctor` prints `ok` for the `backstage` connector. Leave the server running. It listens on `127.0.0.1:8080`, trusts whoever calls it, and keeps the catalog in memory, so keep it on your machine for now.

## 3. Compare the two catalogs

In a second terminal, set `PATH`, `BACKSTAGE_URL` and `SEIKIKA_SECRET_BACKSTAGE_TOKEN` again. List every entity reference on each side and compare the lists:

```sh
refs() {
  jq -r '.[] | "\(.kind):\(.metadata.namespace)/\(.metadata.name)" | ascii_downcase' | sort
}
fields='fields=kind,metadata.name,metadata.namespace'
curl -s -H "Authorization: Bearer $SEIKIKA_SECRET_BACKSTAGE_TOKEN" \
  "$BACKSTAGE_URL/api/catalog/entities?$fields" | refs > backstage.txt
curl -s -H 'x-seikika-user: operator' \
  "http://127.0.0.1:8080/x/backstage/api/catalog/entities?$fields" | refs > seikika.txt
diff backstage.txt seikika.txt
```

If the second request fails with `surface-unavailable`, wait a few seconds and repeat it. Lines that start with `<` exist only in Backstage. Expect these differences and investigate any other:

- `location:` and `template:` entities, which Seikika does not import
- entities of a kind you did not list under `records`
- users, whose name becomes their email with `@` replaced by `-`
- entities outside the `default` namespace, whose namespace gains the prefix `default-`

Two Backstage users with the same email become one user. That is one fewer line in `seikika.txt`.

Next, find relations that did not survive. This command reads the catalog once and prints warnings:

```sh
seikika report portal --all 2>&1 | grep WARN
```

A `relation.dropped` warning counts references to entities that do not exist. A `relation.wrong-kind` warning counts references to the wrong kind, such as a component listed under `consumesApis`. Backstage has the same broken references. Fix them in the descriptor files.

Owners need their own check, because a missing owner group produces no warning. This command lists the owner groups that Backstage does not know, with the number of imported entities each one owns:

```sh
api="$BACKSTAGE_URL/api/catalog/entities"
auth="Authorization: Bearer $SEIKIKA_SECRET_BACKSTAGE_TOKEN"
curl -s -H "$auth" "$api?filter=kind=group&$fields" | refs > groups.txt
curl -s -H "$auth" "$api?fields=kind,relations" |
  jq -r '.[] | select(.kind != "Template") | .relations[]?
    | select(.type == "ownedBy") | .targetRef' |
  grep '^group:' | grep -vxFf groups.txt | sort | uniq -c | sort -rn
```

Nobody belongs to a missing group, so nobody gets an owner's permissions on those entities in step 5. Start with the groups that own the most. Import the real groups and their members into Backstage from your identity provider, or correct the owners. A group without members fixes the relation but still gives nobody access. You can continue with some owners missing, because administrators can still read those entities. Clients that filter by a missing group need the change in step 7.

The running portal picks up your corrections at its next read, within the `freshness` interval.

## 4. Keep the fields your teams use

The package maps the fields in the [package reference](/packages/backstage/#what-each-entity-holds). Annotations, links, labels and API definitions reach Seikika in the raw records but not in the catalog. Add the ones your teams read under a namespace of your own, and replace `platform` with the owner group from step 2. Put this at the top level of `seikika.yaml`. It keeps component annotations and links, and API definitions:

```yaml
kindExtensions:
  - kind: Component
    namespace: source
    owner: group:default/platform
    fields:
      annotations: {type: object}
      links: {type: list, items: object}
    map:
      - from: backstage/backstage-component
        id: "'component:' + record.slug"
        set: >-
          {'annotations': has(record.metadata.annotations) ? record.metadata.annotations : {},
          'links': has(record.metadata.links) ? record.metadata.links : []}
  - kind: API
    namespace: source
    owner: group:default/platform
    fields:
      definition: {type: string}
    map:
      - from: backstage/backstage-api
        id: "'api:' + record.slug"
        set: "{'definition': record.spec.definition}"
```

Restart the server and read one entity. The new values appear as `source.annotations` and `source.links`. The Backstage-compatible API serves them under `spec.source`, not in `metadata`, so a client that reads `metadata.annotations` needs a change.

```sh
seikika get component:default/YOUR-COMPONENT --as operator
```

To carry a custom kind such as `Template`, add it to the connector's `kinds` and `records` lists and define a kind that maps `backstage-template`. [Connector settings](/connectors/backstage/reference/#settings)

## 5. Rewrite the permission policy

Without an authorization model, every caller is an administrator. Seikika refuses shared sign-in modes until you add one.

List the decisions your Backstage `PermissionPolicy` makes, then find each one here:

| Backstage decision | In Seikika |
|---|---|
| Allow every signed-in user to read the catalog | `can_view: viewer from portal`, with `user:*` as the portal's viewer |
| `isEntityOwner` | `owner or member from owner` on the entity's type |
| `isEntityKind` | A separate rule on each kind's type in the model |
| `hasAnnotation`, `hasLabel`, `hasMetadata`, `hasSpec` | Keep the field in step 4, then emit a relationship from it under `authz.tuples` |
| `catalog.entity.refresh` | `can_refresh` |
| `catalog.entity.create`, `catalog.entity.delete`, `catalog.location.*` | Nothing to grant, because Seikika does not write the catalog |
| `scaffolder.*` | The `permission` and `approval` of each [action](/operators/actions/) |
| Permissions that a plugin defines | No equivalent |

**Group membership is wider in Seikika.** Seikika treats a member of a child group as a member of every parent group. Backstage's default sign-in counts only the groups a user belongs to directly. If `infrastructure` is the parent of `team-a`, everyone in `team-a` gains whatever you grant to `infrastructure`. Grant administrator access to a group with no child groups, and check who owns entities through a parent group.

This model lets every signed-in person read everything except resources. Only the owner, the owning group and administrators can read a resource. Save it as `portal/authz/model.fga`:

```text
model
  schema 1.1

type user

type group
  relations
    define member: [user, group#member]

type portal
  relations
    define admin: [user, group#member]
    define viewer: [user:*]

type component
  relations
    define portal: [portal]
    define owner: [user, group]
    define can_view: viewer from portal
    define can_view_details: owner or member from owner or admin from portal
    define can_refresh: owner or member from owner or admin from portal

type api
  relations
    define portal: [portal]
    define owner: [user, group]
    define can_view: viewer from portal
    define can_view_details: owner or member from owner or admin from portal

type system
  relations
    define portal: [portal]
    define owner: [user, group]
    define can_view: viewer from portal
    define can_view_details: owner or member from owner or admin from portal

type domain
  relations
    define portal: [portal]
    define owner: [user, group]
    define can_view: viewer from portal
    define can_view_details: owner or member from owner or admin from portal

type resource
  relations
    define portal: [portal]
    define owner: [user, group]
    define can_view: owner or member from owner or admin from portal
    define can_view_details: owner or member from owner or admin from portal
```

Connect the model to the catalog in `seikika.yaml`. Replace `acme` with your portal's name and `platform` with your administrators' group. Seikika adds group membership itself.

```yaml
authz:
  model: authz/model.fga
  tuples:
    - static:
        - {user: user:*, relation: viewer, object: portal:acme}
        - {user: group:default/platform#member, relation: admin, object: portal:acme}
    - kind: Component
      emit: &owned >-
        [{'user': 'portal:acme', 'relation': 'portal', 'object': entity.id}] +
        (has(entity.owner) && entity.owner != null
        ? [{'user': entity.owner, 'relation': 'owner', 'object': entity.id}] : [])
    - {kind: API, emit: *owned}
    - {kind: System, emit: *owned}
    - {kind: Domain, emit: *owned}
    - {kind: Resource, emit: *owned}
```

Set `SEIKIKA_OPENFGA_BIN` to the path of the OpenFGA program and restart the server. Its log line includes `authorization: OpenFGA`. Then read one resource as two people, using their email addresses. The owner and an administrator get `200`. Anyone else gets `404`, because Seikika does not reveal that the entity exists. Someone with an email that has no User entity gets `403`.

```sh
entity=resource:default%2FYOUR-RESOURCE
for person in owner@acme.example someone-else@acme.example; do
  curl -s -o /dev/null -w "$person %{http_code}\n" -H "x-seikika-user: $person" \
    "http://127.0.0.1:8080/v1/entities/$entity"
done
```

The `operator` name from step 3 is no longer an administrator. To repeat the comparison from now on, use the email of someone in your administrators' group, or the lists will differ by what the caller may not see. After step 6 the header stops working, so send an administrator's token as `Authorization: Bearer` instead.

Test the policy before you rely on it. Save this file as `portal/authz/policy.fga.yaml`. It describes a small invented organization and checks who can read one resource:

```yaml
name: portal policy
model_file: ./model.fga
tuples:
  - {user: user:*, relation: viewer, object: portal:acme}
  - {user: group:default/platform#member, relation: admin, object: portal:acme}
  - {user: user:ada@acme.example, relation: member, object: group:default/payments}
  - {user: user:grace@acme.example, relation: member, object: group:default/platform}
  - {user: portal:acme, relation: portal, object: resource:default/ledger-db}
  - {user: group:default/payments, relation: owner, object: resource:default/ledger-db}
tests:
  - name: only the owning group and administrators read a resource
    check:
      - {user: user:ada@acme.example, object: resource:default/ledger-db, assertions: {can_view: true}}
      - {user: user:grace@acme.example, object: resource:default/ledger-db, assertions: {can_view: true}}
      - {user: user:lin@acme.example, object: resource:default/ledger-db, assertions: {can_view: false}}
```

Add `tests: [authz/policy.fga.yaml]` under `authz` in `seikika.yaml`, beside `model`, and run it:

```sh
seikika test portal
```

The last line reports `tests 1/1, checks 3/3`. Add a case for each decision you listed. The [example portal](https://github.com/seikika/seikika/tree/main/examples/backstage-migration) runs the same policy against imported records.

## 6. Replace sign-in

Backstage signs people in with a provider and matches them to a catalog user with a resolver. In the latest release, Seikika does neither in the browser. It checks a signed token on each request, and something in front of it must obtain that token. In the Next edition, the portal can [sign people in itself](https://seikika.com/next/operators/browser-sign-in/) with an OpenID Connect provider or GitHub, so you can skip the proxy.

| You use in Backstage | What to put in front of Seikika | Mode |
|---|---|---|
| Google IAP | The same proxy | `iap-google` |
| Cloudflare Access | The same proxy | `cloudflare-access` |
| Okta, Auth0, Microsoft Entra ID, Google or another OpenID Connect provider | A proxy that signs people in and forwards the ID token as `Authorization: Bearer` | `oidc` |
| GitHub, GitLab or another provider without a usable ID token | A proxy or identity provider that signs in with it and issues an OpenID Connect token | `oidc` |
| Guest | No shared equivalent. Development mode on your own machine | `dev` |
| Static or service tokens | A personal access token. Give it a name that is nobody's, such as `catalog-reader`, or a catalog user | any |

Seikika finds the caller by the token's `email` claim. Check these before you invite anyone:

- Each person needs a User entity with an email in Backstage. Someone without one gets HTTP 403 with the code `identity-unmapped`.
- The email in the token must be lowercase. The importer lowercases Backstage's emails, and the portal compares them exactly.
- Group claims in the token are ignored. Membership comes from the catalog.

Use Postgres for anything shared, so a restart does not empty the catalog. To rehearse sign-in before you have a proxy, stop the server and start it in token mode:

```sh
export DATABASE_URL=postgres://USER:PASSWORD@HOST:5432/DATABASE
SEIKIKA_AUTH_MODE=token seikika serve portal
```

In the second terminal, set the same `DATABASE_URL`, create a token for one person and confirm who the portal thinks they are:

```sh
seikika token create --user someone@acme.example --label "Sign-in rehearsal"
export SEIKIKA_TOKEN=paste-the-printed-token-here
curl -s -H "Authorization: Bearer $SEIKIKA_TOKEN" http://127.0.0.1:8080/v1/me
```

The response contains the matching `user:` ID, and `"admin":false` for someone outside the administrators' group. The `x-seikika-user` header no longer works in this mode. For the proxy settings, see [Authentication and authorization](/operators/access/#choose-an-authentication-mode). For HTTPS, containers and readiness checks, see [Deploy and operate a portal](/operators/deploy/).

## 7. Move clients and people

1. List what calls `/api/catalog` on Backstage. In each client, change the base URL to `<portal>/x/backstage/api/catalog` and the credential to a personal access token.
2. Create a token for each caller, with `DATABASE_URL` set as in step 6. A token belongs to a catalog user, so first add a user for the service in Backstage if it has none:

   ```yaml
   apiVersion: backstage.io/v1alpha1
   kind: User
   metadata:
     name: svc-deploys
   spec:
     profile:
       email: svc-deploys@acme.example
     memberOf: []
   ```

   Wait until the user is in Seikika, then create the token. A token created earlier gets HTTP 403 with the code `identity-unmapped` until the user arrives.

   ```sh
   seikika token create --user svc-deploys@acme.example --label "Deploy script"
   ```

3. Check every filter the client sends. References in `spec` are written in full in Seikika, and a filter that matches nothing returns an empty list, not an error.

   | The client asks for | Change it to |
   |---|---|
   | `spec.owner=team-a` | `relations.ownedBy=group:default/team-a`, which works on both sides if the group exists. For a missing group, see below |
   | `spec.system=payments` | `relations.partOf=system:default/payments`, which works on both sides |
   | `metadata.annotations.…` or `metadata.labels.…` | The field you added in step 4, under `spec.source` |
   | `user:default/ada` | The user's new name, from `seikika.txt` |
   | `metadata.annotations` or `metadata.title` in the answer | `metadata.annotations` holds Seikika's own annotations, so read yours from `spec.source`. `metadata.title` repeats the name when the entity has no title |

   **An owner group that is missing from the catalog has no `ownedBy` relation in Seikika.** Filtering by that relation returns an empty list, although Backstage returns the entities. Until you import the group, send both filters. An entity that matches either one is returned, on both sides:

   ```text
   filter=relations.ownedBy=group:default/team-a&filter=spec.owner=group:default/team-a
   ```

   Run each client against both portals and compare the results. A client sees only what its user may see. With the policy in step 5, a service user outside the owning group misses resources and the relations that point to them. Add the user to the group that needs the access, or accept the shorter list. Seikika's version of the API is read-only. Registering a location returns HTTP 501.
4. Send people to the new portal and leave Backstage running. Keep `uiUrl` set, so each entity links back to its Backstage page.

To go back, point the clients at Backstage again. Seikika never wrote to it, so nothing there needs restoring.

## 8. Decide when to turn Backstage off

After step 7, people no longer need Backstage's frontend. Seikika still reads the catalog through its backend. Stopping the backend does not delete anything from Seikika, but the catalog stops changing.

**Keep a catalog-only backend.** Remove the frontend, templates and other plugins, and leave the catalog plugin with its providers running as a private service. Your descriptor files, GitHub or LDAP providers and custom processors keep working. This is the lower-risk choice today.

**Read the files directly, in the Next edition.** The Git files connector reads your `catalog-info.yaml` files and sends the records this portal already maps, groups and users included. Set its `deployment` to `default` and every ID stays the same. [Build a portal from catalog files](https://seikika.com/next/operators/catalog-files/)

**Read the sources directly, in the current release.** Seikika 0.17.0 has no packaged replacement for this step. You write the kinds and mappings yourself and stop including the Backstage package:

- The [Git files connector](/connectors/git-files/reference/#read-github-files-or-split-descriptors) reads `catalog-info.yaml` files, with each path listed exactly. It skips `Group`, `User`, `Location` and custom kinds, and it does not expand wildcards or resolve short references such as `owner: platform`. The [Acme example](https://github.com/seikika/seikika/blob/main/examples/acme-live/seikika.yaml) maps its records.
- The [SCIM connector](/connectors/scim/reference/) receives users and groups from an identity provider. It accepts full updates with PUT and refuses PATCH, which many providers send by default. Check yours first.

Run the direct mapping in a second portal and repeat the comparison in step 3 against the first one, as an administrator. The lists compare names only, so also compare the owners, systems and fields your clients read. Turn the backend off when both match.

## What this guide was tested with

The steps were run on December 25, 2026 with Seikika 0.17.0 against a Backstage 1.58.0 app that served the catalog of the [Backstage project's own repository](https://github.com/backstage/backstage/tree/7506439984100ecc42738081339800d00dcdd84f). [Results and limits](https://github.com/seikika/seikika/blob/main/experiments/backstage-migration/README.md)
