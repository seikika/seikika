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
  seikika: "0.19"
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
| `panels` | In the Next edition, show what another tool knows about an entity on its page. | [Show builds, incidents and code quality](https://seikika.com/next/operators/tool-panels/) |
| `scorecards`, `tests` | Declare levels and rules, then check their outcomes with fixtures. | [The repo portal starter](https://github.com/seikika/seikika/tree/main/examples/repo-portal-starter) · [Ratchet options](/operators/ratchets/#choose-what-to-enforce) |
| `authz` | Load an authorization model and provide relationship data. | [Authentication and authorization](/operators/access/) |
| `actions` | Define inputs, approvals, the executor, and how to confirm the result. | [Define a self-service action](/operators/actions/) |
| `federation`, `forges`, `ci` | Give a parent access to child actions and configure where the actions run. | [Federate repository actions](/operators/federate-actions/) |
| `campaigns`, `tracks`, `waivers` | Track improvement and record exceptions. | [Track progress and change a standard](/operators/standards/) |
| `rubrics` | Define criteria for human or agent judgments. | [Assess a catalog entity](/operators/assessments/) |
| `languages` | Say what each file is written in, which projects own it and which tools and standards check it. | [Resolve files to languages and owners](/operators/languages/) |

A served portal reads each connector once when it starts. To pick up later changes, give every record kind that changes a `freshness` value. In the Next edition, the [Git files connector](/connectors/git-files/reference/) needs none for local checkouts, because it notices changed files itself. If a source is down when the portal starts, the latest release needs a restart once the source answers. The Next edition tries again by itself, after 10 seconds at first and at least every 10 minutes.

```yaml
connectors:
  - name: records
    package: builtin:runner
    runtime: in-image
    config: {jobs: [{name: services, command: [./services.sh], kinds: [service], parse: ndjson}]}
    records: [service]
    freshness: {service: 15m}
```

Consult the [manifest JSON Schema](https://github.com/seikika/seikika/blob/main/crates/seikika-model/schema/manifest.schema.json) for required fields, allowed values, and nested properties. Run `seikika validate` for schema checks, cross-references, and Common Expression Language (CEL) expressions. Use `seikika describe portal PATH_TO_PORTAL` to inspect the loaded kinds, fields, and rules as records.

Each guide in the [connector directory](/connectors/) lists its record kinds and setup steps. Find protocol and assessment schemas in [Contracts and schemas](/reference/contracts/). For a complete manifest with connectors and entity mappings, see the [reference portal](https://github.com/seikika/seikika/blob/main/examples/reference-portal/seikika.yaml).
