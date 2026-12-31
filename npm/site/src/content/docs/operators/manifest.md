---
title: Portal manifest reference
description: Look up the configuration that defines a portal, its data, and its standards.
sidebar:
  order: 4
---

The portal reads `seikika.yaml` from the directory you pass to `seikika validate`, `seikika report`, or `seikika serve`. Paths to portal files belong in the manifest alongside the configuration that uses them.

## Minimum manifest

Save this as `seikika.yaml` in an empty practice directory. Run `seikika validate .` there. The manifest declares the `Service` kind. The catalog starts empty because this example supplies no records.

```yaml
apiVersion: seikika.com/v1alpha1
portal:
  name: practice
  owner: group:platform
  seikika: "0.21"
kinds:
  - name: Service
    identityFrom: [native]
    fields:
      title: {type: string}
    sources:
      default: [native]
```

## Main fields

| Field | Purpose | Where to see it |
|---|---|---|
| `apiVersion`, `portal` | Set the manifest format and identify the portal and its owner. `portal.seikika` records the intended major and minor version. | Minimum manifest above |
| `portal.branding` | Set an optional logo and accent color for the portal and generated reports. | [Brand a portal or report](/operators/branding/) |
| `include`, `tools` | Reuse fragments or packages and pin the tools that supply facts. | [Publish a standard](/authors/) |
| `connectors` | Name the records to collect and how the connector runs. | [Connector directory](/connectors/) |
| `connectors[].freshness` | Set how old each record kind may get before a running portal reads it again, such as `service: 15m`. A kind without a value is read when the portal starts. | Example below |
| `kinds` | Define entity fields and map connector records to catalog identities and relationships. | [The catalog](/concepts/catalog/) |
| `kindExtensions` | Add your own fields to a kind that you did not define, such as a kind that Seikika declares in every portal. | [Extend a kind](/concepts/federation/#extend-a-kind-under-your-own-namespace) · [Reserved kinds](https://seikika.com/next/reference/reserved-kinds/) |
| `panels` | From 0.20, show what another tool knows about an entity on its page. | [Show builds, incidents and code quality](/operators/tool-panels/) |
| `scorecards`, `tests` | Declare levels and rules, then check their outcomes with fixtures. | [The repo portal starter](https://github.com/seikika/seikika/tree/main/examples/repo-portal-starter) · [Ratchet options](/operators/ratchets/#choose-what-to-enforce) |
| `authz` | Load an authorization model and provide relationship data. | [Authentication and authorization](/operators/access/) |
| `audit` | In the Next edition, set who reads the audit log and how long it is kept. | [See who did what](https://seikika.com/next/operators/audit-log/) |
| `actions` | Define inputs, approvals, the executor, and how to confirm the result. | [Define a self-service action](/operators/actions/) |
| `federation`, `forges`, `ci` | Give a parent access to child actions and configure where the actions run. | [Federate repository actions](/operators/federate-actions/) |
| `campaigns`, `tracks`, `waivers` | Track improvement and record exceptions. | [Track progress and change a standard](/operators/standards/) |
| `rubrics` | Define criteria for human or agent judgments. | [Assess a catalog entity](/operators/assessments/) |
| `languages` | Say what each file is written in, which projects own it and which tools and standards check it. | [Resolve files to languages and owners](/operators/languages/) |

A served portal reads each connector once when it starts. To pick up later changes, give every record kind that changes a `freshness` value. From 0.20, the [Git files connector](/connectors/git-files/reference/) needs none for local checkouts, because it notices changed files itself. If a source is down when the portal starts, release 0.19 and earlier need a restart once the source answers. From release 0.20, the portal tries again by itself, after 10 seconds at first and at most 10 minutes apart.

```yaml
connectors:
  - name: records
    package: builtin:runner
    runtime: in-image
    config: {jobs: [{name: services, command: [./services.sh], kinds: [service], parse: ndjson}]}
    records: [service]
    freshness: {service: 15m}
```

## Relate entities

Declare the relation on the kind and give its targets in the mapping. The expression returns a list of entity IDs, even for a relation with one target. Return `[]` when there is none. If several connectors report the same entity, it gets the targets of all of them.

```yaml
kinds:
  - name: Team
    identityFrom: [connector:directory]
    fields: {title: {type: string}}
    relations: {parent: {to: Team}}
    sources: {default: [connector:directory]}
    map:
      - from: directory/team
        id: "'team:' + record.slug"
        set: "{'title': record.name}"
        relations: {parent: "record.parent == null ? [] : ['team:' + record.parent]"}
```

If a mapping expression fails for a record, the portal leaves that entity out. `seikika validate` and the server's log do not show the failure. Run `seikika report PATH_TO_PORTAL` to see it, as a line that starts with `WARN kinds[Team].map[0]`. The same report names a relation whose target is not in the catalog. The portal drops that relation.

Expressions can test text with `startsWith`, `endsWith`, `contains` and `matches`, and join it with `+`. They cannot change it, because there is no `split`, `replace`, `substring`, `lowerAscii` or `trim`. Do that work in the connector and send the result as a field.

## Fill one kind from two connectors

`identityFrom` lists the connectors whose records create an entity. `sources` lists the connectors that may set its fields, in order of preference. `default` applies to every field, and `fields` to the ones you name. **A value from a connector that is not listed is dropped without a message.**

```yaml
kinds:
  - name: Team
    identityFrom: [connector:directory]
    fields: {title: {type: string}, oncall: {type: string}}
    sources:
      default: [connector:directory]
      fields: {oncall: [connector:pager]}
    map:
      - from: directory/team
        id: "'team:' + record.slug"
        set: "{'title': record.name}"
      - from: pager/rota
        id: "'team:' + record.team"
        set: "{'oncall': record.oncall}"
```

## Look up the rest

Consult the [manifest JSON Schema](https://github.com/seikika/seikika/blob/main/crates/seikika-model/schema/manifest.schema.json) for required fields, allowed values, and nested properties. The schema also accepts an action's `mcp.promote`, which has no effect yet, and in release 0.22 and earlier `ui.bundles` has none. To change the portal's pages, [add your own pages and components](/authors/portal-components/). Run `seikika validate` for schema checks, cross-references, and Common Expression Language (CEL) expressions. Use `seikika describe portal PATH_TO_PORTAL` to inspect the loaded kinds, fields, and rules as records.

Each guide in the [connector directory](/connectors/) lists its record kinds and setup steps. Find protocol and assessment schemas in [Contracts and schemas](/reference/contracts/). For a complete manifest with connectors and entity mappings, see the [reference portal](https://github.com/seikika/seikika/blob/main/examples/reference-portal/seikika.yaml).
