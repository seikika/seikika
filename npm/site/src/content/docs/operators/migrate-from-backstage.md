---
availability:
  requires: [backstage-takeover]
title: Move from Backstage to Seikika
description: Import a Backstage catalog, check what arrived, rebuild sign-in and permissions, and move clients before you turn anything off.
sidebar:
  order: 14
---

Keep Backstage serving your catalog while you try Seikika alongside it. Compare what a reader can find, what they can see and which tasks they can complete. You can stop at any step before the final switch because Backstage remains the source of the catalog.

This guide walks a platform engineer through moving one Backstage deployment.

To see the whole move as a sequence first, open [How Seikika works and how you switch](/operators/how-it-works/).

To read several Backstage deployments into one portal, use the [Backstage package](/packages/backstage/) instead. To decide whether to move at all, read [Seikika vs Backstage](/compare/backstage/).

## Check what carries over

Read this table before you start. If your teams depend on a row marked **No**, plan its replacement first or keep Backstage for it.

| In Backstage | Carries over | What happens |
|---|---|---|
| Components, APIs, resources, systems, domains | Yes | Each arrives with its title, description, owner, tags, type, lifecycle and relations. |
| Annotations, links, labels, API definitions, other `spec` fields | Yes | They stay with the entity. [Step 4](#4-give-the-fields-you-rely-on-a-name) turns the ones that you rely on into fields of your own. |
| Groups | Yes, with one parent | Name, email, links, annotations, hierarchy and membership arrive. A group that two others list as a child keeps one of them. |
| Users | Yes, without annotations and labels | Name, email, picture, description, links and membership arrive. People who share one email become one person, who is in all of their groups. |
| Entity references in API clients | Yes | The Backstage-compatible API serves every entity under the reference it has in Backstage, users included. |
| Entity references in Seikika itself | Changed | `component:default/checkout` keeps that ID. `component:payments/ledger` becomes `component:default/payments/ledger`, and a person's ID is their email. |
| References to an entity that is not in the catalog | Yes | Clients of the compatible API still see the name. Pages in Seikika do not list a missing API on the components that use it. |
| Custom entity kinds | If you map them | The connector can read them. You write the kind and its mapping. |
| Permission policy | No | Backstage policies are TypeScript. You rewrite the decisions as an authorization model in [step 5](#5-rewrite-the-permission-policy). [Translate common rules](/operators/backstage-permissions/) |
| Sign-in providers and resolvers | No | You set up sign-in again in [step 6](#6-replace-sign-in), with one OpenID Connect provider, GitHub or a proxy. |
| Kubernetes plugin | If you add a connector | A component [shows its workloads](/operators/kubernetes/) from the same annotations, with events and current CPU and memory use. Logs are off until you [allow them](/operators/kubernetes/#let-people-read-logs). There is no shell. |
| Software Templates | If you import them | From release 0.21, the portal [runs your template files](/operators/backstage-templates/) unchanged when their steps are supported, on GitHub or GitLab. An import lists what each one needs. Rebuild the others as a [self-service action](/operators/actions/) or [create a repository from a template](/operators/create-service/). Run history stays in Backstage. |
| TechDocs | If you add a connector | The portal [shows TechDocs folders](/operators/documentation/) from your repositories without a build. MkDocs plugins and themes do not run. |
| Frontend and backend plugins | No | Seikika loads no Backstage plugins. A portal [shows twelve tools and a tech radar](/operators/tool-panels/) mostly from the annotations their plugins read. In release 0.23, cost insights and several others have no equivalent. The Next edition has [a page for costs](/operators/tool-panels/#show-what-components-cost). [Decide what to build for each plugin](/operators/move-plugins/). |
| Registering an entity from the portal | No | The catalog is read-only through Seikika. People change the source files. |
| Search across docs | Yes | Search covers entities, and the documentation and APIs that the portal shows. |
| Notifications | Changed | Everyone gets [an inbox](/operators/notifications/) for approvals, run results and messages from connectors. Messages in Backstage stay there. |
| Stars, user settings | No | Seikika has no equivalent. |

## Before you start

You need:

- a Backstage backend that serves `/api/catalog/entities/by-query`, and permission to change its `app-config.yaml`
- Bash, `curl`, `jq`, and a machine that can reach the backend
- Seikika's CLI and these programs from the same release, on your `PATH`: `seikika-connector-assessments`, `seikika-connector-runner`, `seikika-connector-backstage` and `seikika-surface-backstage` ([installation](/start/install/#install-a-connector))
- for step 5, the [OpenFGA server](https://github.com/openfga/openfga/releases/tag/v1.23.1), which Seikika starts to answer permission checks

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
            permissionAttribute: {action: read}
```

Keep the `permissionAttribute` line. Without it, the token can also register and delete locations.

In the terminal you use for this guide, set the backend's address and the same token. Then count the entities by kind:

```sh
export BACKSTAGE_URL=http://127.0.0.1:7007
export SEIKIKA_SECRET_BACKSTAGE_TOKEN=paste-the-token-here
curl -s -H "Authorization: Bearer $SEIKIKA_SECRET_BACKSTAGE_TOKEN" \
  "$BACKSTAGE_URL/api/catalog/entity-facets?facet=kind" | jq -c '.facets.kind[]'
```

You see one line per kind, such as `{"value":"Component","count":260}`. If `jq` reports `Cannot iterate over null`, Backstage refused the token, so check its value and that the backend restarted. If nothing is printed, the token is valid but your permission policy hides the catalog from it. [Token troubleshooting](/connectors/backstage/reference/#reads-and-failures)

After a restart, Backstage fills its catalog over a few minutes. Run the command again until the counts stop changing. Seikika copies what is there, so an early start gives you a partial catalog until its next read.

## 2. Create the portal

Create a directory named `portal` and save this file in it as `seikika.yaml`. Replace `acme`, the title, the owner and `uiUrl` with your own values, and `0.20` with the version that `seikika --version` prints. The owner is the ID of the group that runs the portal. For `group:tsg/platform` in Backstage that is `group:default/tsg/platform`, because `default` goes in front of every name.

```yaml
apiVersion: seikika.com/v1alpha1

portal:
  name: acme
  title: Acme developer portal
  owner: group:default/platform
  seikika: "0.22"

include:
  - package: github:seikika/seikika/packages/backstage@v0.22.0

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
    config: {origin: acme, deployment: default}
```

Keep both `deployment: default` lines. The first puts that word in front of every name, so an entity from Backstage's `default` namespace keeps its Backstage reference as its ID. The second makes [Backstage's own catalog API](/connectors/backstage/surface/), which the `surfaces` entry serves, use the references of that Backstage, in every namespace and for users. You use that API to compare the two and later to move clients.

`freshness` tells the running portal how often to read each kind again. Without it, Seikika reads Backstage once and later changes never appear. If Backstage is down when Seikika starts, the log says so and Seikika tries again by itself, first after 10 seconds and then less often.

Fetch the package, check the manifest and start the portal:

```sh
seikika install portal
seikika validate portal
seikika doctor portal
seikika serve portal
```

`install` writes `seikika.lock`, which pins the package when it comes from GitHub. Commit it with the manifest. `validate` prints `0 error(s)`, and `doctor` prints `ok` for the `backstage` connector. Leave the server running. It listens on `127.0.0.1:8080`, trusts whoever calls it, and keeps the catalog in memory, so keep it on your machine for now. To use another port, add `--listen 127.0.0.1:PORT` and set `SEIKIKA_URL=http://127.0.0.1:PORT` for the other commands.

## 3. Compare the two catalogs

This compares every entity, relation and field. Save it as `facts.jq`. It prints one line for each fact in a catalog, and leaves out what Seikika does not import:

```text
.[] | select(.kind | IN("Location", "Template") | not)
| ("\(.kind):\(.metadata.namespace)/\(.metadata.name)" | ascii_downcase) as $ref
| .metadata.annotations |= with_entries(select(.key
    | test("^seikika.com/|^backstage.io/(managed-by|view-url|edit-url|orphan)") | not))
| "\($ref) exists",
  (.relations[]? | select(.targetRef | test("^(location|template):") | not)
    | "\($ref) \(.type) \(.targetRef)"),
  ({metadata: (.metadata | del(.uid, .etag)), spec}
    | paths(scalars) as $p | getpath($p) | select(. != null and . != "")
    | "\($ref) \($p | map(strings) | join(".")) = \(tojson)")
```

In a second terminal, set `PATH`, `BACKSTAGE_URL` and `SEIKIKA_SECRET_BACKSTAGE_TOKEN` again. Read both catalogs and compare the lines:

```sh
auth="Authorization: Bearer $SEIKIKA_SECRET_BACKSTAGE_TOKEN"
curl -s -H "$auth" "$BACKSTAGE_URL/api/catalog/entities" > backstage.json
curl -s -H 'x-seikika-user: operator' \
  http://127.0.0.1:8080/x/backstage/api/catalog/entities > seikika.json
for side in backstage seikika; do jq -r -f facts.jq $side.json | sort > $side.txt; done
diff backstage.txt seikika.txt
```

If the second request fails with `surface-unavailable`, wait a few seconds and repeat it. Lines that start with `<` exist only in Backstage. Expect these and investigate any other:

| Line | Why |
|---|---|
| `< component:… consumesApi …`, `providesApi`, `apiConsumedBy` and `spec.consumesApis` | The target is not an API. Correct the reference in the file |
| `< group:… childOf …`, `parentOf` and `spec.children` | Two groups list the same child and Seikika keeps one of them, or the child does not exist |
| `< user:… exists`, and changed `memberOf` and `hasMember` lines | People with the same email are one person in Seikika, with the groups of all of them. **If one of them is an administrator, all of them are.** Give each their own email |
| `> group:… spec.children` or `spec.members` | The other end says it: a child names this group as its parent, or a person lists it. Backstage has those only as relations |
| `< … spec.dependencyOf` | Only the relation arrives, not the key. The other end can gain `spec.dependsOn` |
| `< system:… spec.dependsOn`, `spec.system` | Backstage defines no such key for a System, and makes no relation from it |
| `< group:… hasMember …` and `spec.members` | The member has no User entity. Import your people first |
| `< user:… metadata.labels` or `metadata.annotations` | Seikika does not keep these for people |
| Two lines that differ in uppercase and lowercase | Emails are stored in lowercase. A reference is written like the name of the entity, or in lowercase if that is missing |

Entities of a kind that you did not list under `records` are missing too. The comparison skips empty lists: a component's `providesApis: []` is left out in Seikika, so check clients that expect a list.

**Next, check the references,** because the owners decide in step 5 who gets access. Save this as `missing.jq`:

```text
(map("\(.kind):\(.metadata.namespace)/\(.metadata.name)" | ascii_downcase)) as $known
| [.[] | select(.kind | IN("Location", "Template") | not) | .relations[]?
   | select(.targetRef | IN($known[]) | not) | "\(.type) \(.targetRef)"]
| group_by(.) | sort_by(-length)[] | "\(length) \(.[0])"
```

It prints each relation to something that is not in the catalog, with the number of entities that have it. Start with the `ownedBy` lines:

```sh
jq -r -f missing.jq backstage.json
```

A target can be missing although its file is correct. If an API's definition is on a host that Backstage may not read, Backstage leaves out the whole entity and its log has `NotAllowedError`. Allow the host under `backend.reading.allow` or add an integration for it.

Nobody belongs to a missing group, so nobody gets an owner's permissions on those entities. Import the real groups and people into Backstage from your identity provider, or correct the owners. A group without members fixes the reference but still gives nobody access. You can continue with some owners missing, because administrators can still read those entities.

If your catalog has no groups or users at all, import at least your administrators and one team before step 5, in a file such as `org.yaml` that you add to `catalog.locations`. A person signs in as a User entity with their email, so without one only programs can use the portal.

The running portal picks up your corrections at its next read, within the `freshness` interval. To see a change to an existing entity at once, run `seikika refresh ID --as operator`. After step 6, use `--token` with an administrator's token instead. A new entity waits for the next read.

## 4. Give the fields you rely on a name

Everything in a descriptor reaches the entity, except the annotations and labels of people. Fields that every catalog has are in the [package reference](/packages/backstage/#what-each-entity-holds). Annotations are in `annotations`, links in `links`, and what has no field of its own is in `backstage.metadata` and `backstage.spec`. The compatible API serves all of it where Backstage does. Read one entity to see it:

```sh
seikika get component:default/YOUR-COMPONENT --as operator
```

If nothing in Seikika needs to use those values, go to step 5. To show one on the page, filter by it or check it with a rule, give it a field with a type and a name. This keeps the source repository of a component. Put it at the top level of `seikika.yaml`, and replace `platform` with the owner group from step 2:

```yaml
kindExtensions:
  - kind: Component
    namespace: source
    owner: group:default/platform
    fields:
      repository: {type: string}
    map:
      - from: backstage/backstage-component
        id: "'component:' + record.slug"
        set: >-
          {'repository': has(record.metadata.annotations) &&
          'github.com/project-slug' in record.metadata.annotations ?
          record.metadata.annotations['github.com/project-slug'] : null}
```

Restart the server and read the entity again. The value appears as `source.repository`.

To carry a custom kind such as `Template`, add it to the connector's `kinds` and `records` lists and define a kind that maps `backstage-template`. Give the kind a type in the model of step 5. For the compatible API, also set `kinds` in the `config` of the `surfaces` entry. That list replaces the default, so name every kind that you serve. [Connector settings](/connectors/backstage/reference/#settings)

## 5. Rewrite the permission policy

Without an authorization model, every caller is an administrator. Seikika refuses shared sign-in modes until you add one.

List the decisions your Backstage `PermissionPolicy` makes, then find each one here:

| Backstage decision | In Seikika |
|---|---|
| Allow every signed-in user to read the catalog | `can_view: viewer from portal`, with `user:*` as the portal's viewer |
| `isEntityOwner` | `owner or member from owner` on the entity's type |
| `isEntityKind` | A separate rule on each kind's type in the model |
| `hasAnnotation`, `hasLabel`, `hasMetadata`, `hasSpec` | Name the field in step 4, then emit a relationship from it under `authz.tuples` |
| `catalog.entity.refresh` | `can_refresh` |
| `catalog.entity.create`, `catalog.entity.delete`, `catalog.location.*` | Nothing to grant, because Seikika does not write the catalog |
| `scaffolder.*` | The `permission` and `approval` of each [action](/operators/actions/) |
| Permissions that a plugin defines | No equivalent |

**Group membership is wider in Seikika.** Seikika treats a member of a child group as a member of every parent group. Backstage's default sign-in counts only the groups a user belongs to directly. If `infrastructure` is the parent of `team-a`, everyone in `team-a` gains whatever you grant to `infrastructure`. Grant administrator access to a group with no child groups, and check who owns entities through a parent group.

**If your Backstage has no policy, everyone who signs in reads everything.** To keep that, use the model below with one change: on `type resource`, write `define can_view: viewer from portal`. The policy test further down then expects `can_view: true` for all three people.

As written, the model lets every signed-in person read everything except resources. Only the owner, the owning group and administrators can read a resource, and everyone else misses resources without an error. Save it as `portal/authz/model.fga`:

```text
model
  schema 1.1

type user

type group
  relations
    define member: [user, group#member]
    define can_view_details: member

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

Set `SEIKIKA_OPENFGA_BIN` to the path of the OpenFGA program and restart the server. Its log line includes `authorization: OpenFGA`.

Then read one resource as two people, using their email addresses. The owner and an administrator get `200`. Anyone else gets `404`.

The resource's name can still show to them, on a component that lists it under `dependsOn`. Someone with an email that has no User entity gets `403`. A person who is not an administrator also sees `{"redacted":true}` in place of people's emails.

```sh
entity=resource:default%2FYOUR-RESOURCE
for person in owner@acme.example someone-else@acme.example; do
  curl -s -o /dev/null -w "$person %{http_code}\n" -H "x-seikika-user: $person" \
    "http://127.0.0.1:8080/v1/entities/$entity"
done
```

The `operator` name from step 3 is no longer an administrator. To repeat the comparison from now on, use the email of someone in your administrators' group, or the lists will differ by what the caller may not see. After step 6 the header stops working, so send an administrator's token as `Authorization: Bearer` instead.

Test the policy before you rely on it. Save this file as `portal/authz/policy.fga.yaml`. It describes a small invented organization and checks who can read one resource, so its people and `ledger-db` need not exist. Replace only `acme` and `group:default/platform`, as in `seikika.yaml`:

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

Backstage signs people in with a provider and matches them to a catalog user with a resolver. A Seikika portal can [sign people in itself](/operators/browser-sign-in/) with an OpenID Connect provider or GitHub. If you already run a proxy that signs people in, Seikika can check its signed token on each request instead:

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
- The email in the token must be the one in Backstage. Uppercase and lowercase count as the same.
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

**To change `seikika.yaml` or the policy from now on,** edit the file and restart the portal. From release 0.21, a new version takes over by itself. Going back to one that the database already served needs an approval, and 0.20 and earlier ask for it after each change. Until then, clients get HTTP 503 with the code `policy-not-approved`, and the log names the setting to restart with. [Roll out a shared policy](/operators/access/#roll-out-a-shared-policy-on-postgres)

## 7. Move clients and people

1. List what calls `/api/catalog` on Backstage. In each client, change the base URL to `<portal>/x/backstage/api/catalog` and the credential to a personal access token.
2. Create a token for each caller, with `DATABASE_URL` set as in step 6. Choose a name that is nobody's. The `read` scope can change nothing. A client can still ask the compatible API to refresh an entity, if the policy lets the caller, but the `seikika refresh` command needs a full token. Add `--expires-in 90d` to make the token end by itself:

   ```sh
   seikika token create --user svc-deploys --scope read --label "Deploy script"
   ```

   This caller sees what every signed-in person sees. With the policy in step 5 it misses all resources, the relations that start from them, and people's emails, with no error. Choose what each caller may read before you compare its results:

   - **The resources of one team:** add a User entity for it to that team in Backstage, and create the token with that user's email.
   - **Everything, emails included:** grant the caller `admin` under `static` in `authz.tuples`, with `{user: user:svc-deploys, relation: admin, object: portal:acme}`, and give it only tokens with `--scope read`. It then sees all that an administrator sees and can change nothing. A full token for the same name could.
3. Run each client against both portals and compare the results. For the entities that came from Backstage, the compatible API writes references as your files do, so `spec.owner` stays `team-a` if the file says so, and filters match what they match in Backstage. These answers differ:

   | The client asks for | What changes |
   |---|---|
   | `kind=location`, `kind=template` | Nothing is returned, because they are not imported. [Step 4](#4-give-the-fields-you-rely-on-a-name) says how to carry templates |
   | `backstage.io/managed-by-location` | It names the portal, not the source file |
   | Every annotation | There are more, which start with `seikika.com/` |
   | `metadata.uid`, `metadata.etag` | Different values, so do not carry stored ones over |
   | `spec` | It also has the fields that you added in step 4, on every entity of the kind, and no `dependencyOf` |
   | A list without an order | It is sorted by reference. Ask for an order if the client needs one |
   | `fullTextFilterTerm` without `fullTextFilterFields` | Every field is searched. Backstage searches only the field it sorts by |
   | `POST /entities/by-query`, `POST /entity-facets` | HTTP 501. The Backstage client sends these only when code gives it a `query`. Use `filter` instead |
   | `/ancestry` | Only the entity itself, without the locations it came from |
   | `GET /locations` | An empty list. Every write, such as registering a location, returns HTTP 501 |

4. Send people to the new portal and leave Backstage running. Keep `uiUrl` set, so each entity links back to its Backstage page.

To go back, point the clients at Backstage again. Seikika never wrote to it, so nothing there needs restoring.

## 8. Decide when to turn Backstage off

After step 7, people no longer need Backstage's frontend. Seikika still reads the catalog through its backend. Stopping the backend does not delete anything from Seikika, but the catalog stops changing.

**Keep a catalog-only backend.** Remove the frontend, templates and other plugins, and leave the catalog plugin with its providers running as a private service. Your descriptor files, GitHub or LDAP providers and custom processors keep working. This is the lower-risk choice today.

**Read the files directly.** The Git files connector reads your `catalog-info.yaml` files and sends the records this portal already maps, groups and users included. Set its `deployment` to `default` and every ID stays the same. It takes these steps:

1. Check out every repository that has a file in `catalog.locations` in Backstage's configuration, or that Backstage discovers. Seikika follows no URLs. If your files are on GitHub, the portal can [read them there](/operators/catalog-files/) instead.
2. Create a second portal with [Build a shared portal from catalog files](/operators/catalog-files/), with its own `--name` and database. Add each descriptor below the top of a repository to `paths`, by path or pattern.
3. Copy these parts of the first portal's `seikika.yaml`, because `init` does not know them:

   | Part | What to change |
   |---|---|
   | `surfaces` | `origin`, to the new portal's name. Without the entry, moved clients get HTTP 404 with the code `unknown-surface` |
   | `kindExtensions` from step 4 | `from: backstage/backstage-component` becomes `from: catalog/backstage-component`, the name of the new connector |
   | `authz` and the policy from step 5 | The portal's name in `portal:acme`. `init` wrote an `authz` block too. Keep its model if yours has no other rules, and add your grants and tests |
   | The grants of your clients from step 7 | The same. Then create their tokens again, because tokens stay with their database |

4. Correct what the log of the new portal names. When two repositories declare one entity, Backstage picks one and Seikika uses neither, unless the portal already had the entity from one of them. When one repository declares it twice, Seikika uses one of them, which may not be Backstage's choice.
5. Save each API definition that comes from a URL as a file beside its descriptor, and name it with `$text`. Do this while Backstage still serves them. A Backstage that reads checkouts through `type: file` locations cannot follow such a `$text`, so let the new portal read a copy until you turn Backstage off. Without it, the compatible API answers `unknown` as the definition.

**Get groups and users from your identity provider.** The [SCIM connector](/connectors/scim/reference/) receives them. Through release 0.20, it accepts full updates with PUT and refuses PATCH, which many providers send by default. From release 0.21, it accepts what [Entra ID and Okta](/operators/provisioning/) send.

Run the new portal beside the first one, on another port, and repeat the comparison in step 3 between the two, as an administrator. Run your clients against both as well. Turn the backend off when both match, and change the clients' base URL and token.

## What this guide was tested with

On December 25, 2026, two agents used version 0.17.0 of Seikika with a Backstage 1.58.0 app serving the catalog of the [Backstage project's own repository](https://github.com/backstage/backstage/tree/7506439984100ecc42738081339800d00dcdd84f). They kept Backstage running and used a locally signed token. The later comparison of catalog files covered the records only. Verify sign-in and client behavior in your own environment before cutover. [Results and limits](https://github.com/seikika/seikika/blob/main/experiments/backstage-migration/README.md)
