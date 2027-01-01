---
title: Port connector configuration
description: Configure Port machine credentials, catalog reads, and delegated self-service actions.
sidebar:
  label: Configuration
  order: 2
---

Give each Port installation its own connector entry. To turn those records into catalog entries and score the implementation, include the [Port catalog standards package](/packages/port/).

[Connector overview](/connectors/port/) · [Worked example](/connectors/port/example/)

## Settings

| Setting | Default or requirement | Behavior |
| --- | --- | --- |
| `installation` | Required | Stable label of up to 63 lowercase letters, digits, or hyphens. Each installation keeps its own catalog identity. |
| `url` | `https://api.port.io` | Use the regional API origin. US accounts use `https://api.us.port.io`. HTTPS is required outside loopback. A suffix of `/v1` is optional. |
| `clientId` and `clientSecret` | Required | Secret references for the Port machine credentials. |
| `blueprints` | All visible | Optional array of exact blueprint identifiers. A missing configured blueprint fails the snapshot. |
| `allowEmpty` | `false` | Accept an empty blueprint inventory when the account is intentionally empty. |
| `includeWorkflows` | `false` | Read modern workflow summaries along with legacy self-service actions. |
| `actions` | Empty | Map each Seikika action name to a Port `identifier`. Use `remote: workflow` for a modern workflow. Use `triggerNode` if the workflow requires a particular trigger. `unversionedTrigger: {expectedVersion}` accepts a trigger that Port does not version. [Port actions](/connectors/port/) |
| `journalDir` | Required for actions | Existing absolute path to a persistent directory. Workers for the same portal must share atomic file creation and rename on this directory. From release 0.21, choose one that does not contain the server's state directory. |
| `uiUrl` | Omitted | Optional Port app URL to link to the legacy self-service page. |

## Read an installation

```yaml
connectors:
  - name: acme
    package: builtin:port
    runtime: in-image
    config:
      installation: acme
      clientId: ${secret:acme-port-id}
      clientSecret: ${secret:acme-port-secret}
      blueprints: [service]
    records: [port-entity, port-blueprint, port-action, port-scorecard]
    refresh: {port-entity: [external_ids]}
```

Provide Port credentials with catalog read access. If a read fails, check the configured region, identity, and blueprint list. An HTTP 429 or 503 may include the upstream retry interval. A failed page leaves the previous snapshot available.

## Delegate a self-service action

Add `port-run` to the connector's records and `port-run: [external_ids]` to its refresh map. Bind the Seikika action name in the connector's `actions` map. Set `executor.identity` to `service`, declare the input schema, and set the Seikika permission that should control execution. Port applies the configured machine identity and its own approval policy. For entity-bound legacy actions, preview checks that the entity belongs to the configured installation and blueprint.

Configure the persistent journal before exposing the action. If a submission remains reserved after an interrupted response, inspect the action's run history in Port before creating another Seikika run. [Action and journal example](https://github.com/seikika/seikika/tree/main/examples/port-federation#use-live-port-installations)

### Modern workflow execution

Port starts the currently active version of a workflow. See the setup and limits for your Seikika version. [Modern workflow execution](/connectors/port/#modern-workflow-execution)

## Serve Port-compatible catalog reads

Declare `builtin:port` under `surfaces` instead of `connectors` for a Port-shaped view of a Seikika catalog. A client reads the declared mount through Seikika's access policy. Configure the machine-token exchange when a client expects Port-style authentication. [Surface configuration](https://github.com/seikika/seikika/tree/main/crates/seikika-surface-port) · [Capability diagrams](/connectors/port/capabilities/)
