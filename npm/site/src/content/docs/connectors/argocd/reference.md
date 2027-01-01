---
title: Argo CD connector configuration
description: Settings, record kinds, the sync action and likely failures for the Argo CD connector.
sidebar:
  label: Configuration
  order: 2
---

In `seikika.yaml`, find the entry for this connector and put these settings under `config`.

[Connector overview](/connectors/argocd/) · [Worked example](/connectors/argocd/example/)

## Settings

| Setting | Default or requirement | How to use it |
| --- | --- | --- |
| `url` | Required | HTTP(S) base of the Argo CD API server, without credentials. |
| `token` | Omitted | Secret-backed Argo CD account token, sent as a bearer token. Without it, only an Argo CD that allows anonymous access answers. |
| `publicUrl` | Same as `url` | Browser-facing Argo CD base for the application links in records and runs. |
| `projects` | All projects | List of Argo CD project names. Applications in other projects are neither read nor synced. |

The token's Argo CD role needs `applications, get` on the applications to read them, and `applications, sync` to run the action. Argo CD also checks `sync` when the connector terminates a sync on cancel. A token with only `get` reads every application, and each run fails with Argo CD's `permission denied`. [Argo CD RBAC](https://argo-cd.readthedocs.io/en/stable/operator-manual/rbac/) · [Server checks at v3.2.0](https://github.com/argoproj/argo-cd/blob/v3.2.0/server/application/application.go)

## Declare the connector

Declare both record kinds and the scopes Seikika uses to refresh them. `seikika validate` reports `xref.refresh-scope` if an action's verification refresh uses a scope the connector does not declare.

```yaml
connectors:
  - name: argocd
    package: builtin:argocd
    runtime: in-image
    config:
      url: ${env:ARGOCD_URL}
      token: ${secret:argocd-token}
      publicUrl: https://argocd.example.com
    records: [argocd-application, argocd-sync]
    refresh:
      argocd-application: [external_ids]
      argocd-sync: [external_ids]
```

## Record kinds

| Kind | External ID | Fields |
| --- | --- | --- |
| `argocd-application` | `argocd:<namespace>/<name>` | `name`, `namespace`, `project`, `url`, `labels`, `source` (`repoURL`, `path`, `chart`, `targetRevision`), `destination`, `syncStatus`, `syncRevision`, `healthStatus`, `healthMessage`, `autoSync`, `autoPrune`, `selfHeal`, `operationPending`, `operation` (`phase`, `message`, `revision`, `startedAt`, `finishedAt`, `initiatedBy`, `runId`), and the counts `outOfSyncResources`, `unhealthyResources` and `prunableResources`. For an application with several sources, `source` is the first and `sources` lists all. |
| `argocd-sync` | `argocd:<namespace>/<name>/sync/<run id>` | `application`, `runId`, `state` (`pending`, `running`, `succeeded`, `failed`, `cancelled`), `phase`, `message`, `revision`, `startedAt`, `finishedAt`, and `outputs.revision` once it succeeds. |

The connector leaves out times Argo CD changes on every reconcile, so an unchanged application reads the same twice. A resync reads every application the token can list and closes the snapshot only when the whole list was read. Argo CD answers `permission denied` for an application that does not exist; the connector then checks the application list, and reports the ID not found only if the list does not contain it either.

The list hides applications the token may not `get`, so an application whose permission was revoked is reported not found, as a resync would drop it. A response that is not Argo CD's own, such as an HTML page or a 404 for a wrong `url` path, fails the read and removes nothing.

## The sync action

Declare an action with `executor: {type: connector, connector: argocd}`. The connector reads the application from the entity's `argocdApplication` field, or from an `application` input, as an `argocd-application` external ID. It takes the optional inputs `revision` and `prune`.

| Step | What the connector does |
| --- | --- |
| Preview | Reads the application. Reports an `update` effect, and with `prune` a `delete` effect on `<id>/pruned`. Blocks while another operation waits or runs. Warns about automated sync, a sync of an already Synced application, resources that need pruning, and a Degraded or Missing application. |
| Run | Refuses unless every effect was confirmed. Starts the sync with the run ID and command ID in the operation's `info`, so a run delivered twice, even at the same time, starts one sync. Completes tracking the `argocd-sync` record. |
| Track | Seikika refreshes the `argocd-sync` record until its state is `succeeded`, `failed` or `cancelled`. A failed sync fails the run with Argo CD's message. |
| Verify | Declare `expect.refresh` for the application, so Seikika reads it again before it checks the postcondition. |
| Cancel | Terminates the sync if it has not ended, found by the command ID Argo CD kept with the operation. A sync the controller has not started yet is waited for, up to 10 seconds, because Argo CD terminates the current operation, which until then is the previous one. |

```yaml
actions:
  - name: sync
    kind: Application
    description: Sync this application and wait until Argo CD reports it Synced.
    inputs:
      type: object
      properties:
        revision: {type: string}
        prune: {type: boolean, default: false}
    executor: {type: connector, connector: argocd, identity: service}
    expect:
      postcondition: entity.syncStatus == 'Synced' && entity.syncRevision == outputs.revision
      refresh:
        - {connector: argocd, kind: argocd-application, ids: "[entity.argocdApplication]"}
      within: 5m
    annotations: {destructive: false, idempotent: true, openWorld: true}
```

If a preview is blocked by "an operation is running", wait for it or terminate it in Argo CD. Argo CD keeps only the latest operation. If another sync, such as an automated one, replaces the run's sync before Seikika reads it again, the run times out.

A run delivered again after that starts a new sync. If a run fails with HTTP 403, the token lacks `applications, sync` for that project. If every read fails with HTTP 401, the token is wrong or expired.

[Connector implementation](https://github.com/seikika/seikika/tree/main/crates/seikika-connector-argocd/src) · [Example portal](https://github.com/seikika/seikika/tree/main/examples/argocd) · [Portal manifest](/operators/manifest/)
