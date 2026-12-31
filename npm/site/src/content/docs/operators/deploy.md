---
title: Deploy and operate a portal
description: Start a portal with Postgres and OpenFGA, check readiness, and verify the rollout.
sidebar:
  order: 5
---

A shared portal needs a validated configuration, a persistent Postgres database, identities for callers, and the connector binaries and credentials the manifest requires. Use the [local tutorial](/start/portal/) to try the product with fixtures before configuring a shared deployment.

To apply your organization's branding, [add a logo and brand color](/operators/branding/) before validating and deploying the manifest.

## Choose where it runs

| You have | Start with |
|---|---|
| A Kubernetes cluster | The Helm chart, in the Next edition's [Kubernetes guide](https://seikika.com/next/operators/deploy-kubernetes/) |
| A Linux host or a virtual machine | [A systemd service behind Caddy](https://github.com/seikika/seikika/tree/main/examples/linux-host) |
| Docker Compose | [Three instances behind HAProxy](https://github.com/seikika/seikika/tree/main/examples/high-availability) |
| Cloudflare | [A Worker and a Container](https://github.com/seikika/seikika/tree/main/examples/cloudflare-containers) |
| Another platform that runs containers | This page. One image and a Postgres database are enough |

## Prepare the deployment

1. Choose a [release or source revision](/start/versions/) and pin it. For a container, replace `<version>` in `ghcr.io/seikika/seikika:<version>` with a [published image tag](https://github.com/seikika/seikika/pkgs/container/seikika) and add your portal directory at `/portal`. The [image Dockerfile](https://github.com/seikika/seikika/blob/v0.21.0/image/Dockerfile) lists what it contains. Without a container, put the CLI and required connectors on the host, and install OpenFGA. `seikika install` puts packages and OpenFGA in the cache of the user who runs it. If the portal runs as another user, or as one without a home directory, set `SEIKIKA_CACHE_DIR` to the same absolute path for both.
2. Provision Postgres. Use a database for this portal and store its connection URL as a secret. Configure transport security for the database. If OpenFGA needs a different connection URL, set `SEIKIKA_OPENFGA_DATASTORE_URI`.
3. Configure [authentication and authorization](/operators/access/) and [connector secrets](/operators/secrets/). Keep the service behind HTTPS and limit access to internal endpoints such as `/metrics`. Set `SEIKIKA_CONNECTOR_CONFINEMENT=required` on a host with Landlock if the deployment depends on connector confinement.
4. Run `seikika validate PATH_TO_PORTAL`, `seikika test PATH_TO_PORTAL`, and `seikika doctor PATH_TO_PORTAL`. Replace `PATH_TO_PORTAL` with the directory that holds the manifest.

If your deployment cannot pull from GHCR, build the container locally from the public release archives. [Build a release image locally](https://github.com/seikika/seikika/blob/main/docs/RELEASING.md#build-a-release-image-locally)

## Start the service

Set `DATABASE_URL`, the settings for your [authentication mode](/operators/access/), and the connector settings in your service environment. On a host without a container, set the shell variable `PATH_TO_PORTAL` to the absolute path to the portal directory. The following command uses token authentication and binds loopback for a reverse proxy on the same machine.

```bash
SEIKIKA_AUTH_MODE=token seikika serve "$PATH_TO_PORTAL" \
  --listen 127.0.0.1:8080 --database-url "$DATABASE_URL"
```

A container host can set `PORT` to bind on all interfaces inside the container. An explicit `--listen`, or `SEIKIKA_LISTEN`, wins over `PORT`. Route traffic through your host's access controls before exposing the port.

For a full local simulation with Postgres, a Git service, and connector inputs, follow [the Acme example](https://github.com/seikika/seikika/tree/main/examples/acme-live). Its credentials and development identity settings are for a practice environment.

For Cloudflare, deploy a Worker and one Container with a direct PostgreSQL connection. The example includes authorization for a parent portal and the configuration for passing secrets into the container. [Cloudflare Containers example](https://github.com/seikika/seikika/tree/main/examples/cloudflare-containers)

## Verify the rollout

```bash
curl -fsS http://127.0.0.1:8080/healthz
curl -fsS http://127.0.0.1:8080/readyz
```

`/healthz` shows that the process answers. `/readyz` returns `"ready":true` and a snapshot after the first catalog is available. Check its connector confinement counts. Verify that an authenticated user can read a known entity, that a caller without access receives a redacted result or denial, and that a connector has supplied recent data. See [the HTTP API reference](/users/api/) for requests you can adapt.

From release 0.21, one command does most of this and compares the portal with the directory that you deployed. It does not look at what a particular reader may see:

```bash
export SEIKIKA_TOKEN=...
seikika verify PATH_TO_PORTAL --url https://portal.example.com
```

It needs a token of an administrator. From release 0.22, with `--sources`, it also reads your sources where you run it, compares every entity and field with the portal, and names what differs. A token with `--scope read` is then enough, and the checks that need an administrator are skipped. It tries again for up to 60 seconds, because a new instance first reads its sources. Change that with `--timeout`. It exits with 1 when a check fails, so a deployment script can go back to the previous image.

| Check | What a failure means |
|---|---|
| `ready` | `/readyz` does not answer 200. The other checks are left out |
| `strangers` | The portal answers a caller without a credential, or takes a caller for the user that a header names. Set an [authentication mode](/operators/access/) |
| `policy` | The portal runs another manifest or access model than this directory, or runs without its access model. A portal on 0.19 or earlier always fails here |
| `catalog` | The token is not an administrator's, a connector did not start or has not finished its first read, or the catalog is empty |
| `sources` | With `--sources`: an entity is missing, too many or different. A source that changed a moment ago can differ until the portal has read it |
| `connectors` | The latest read of a source failed, or the portal [holds removals back](/operators/observability/) |
| `agents` | `/mcp` lists no tools |

Each request can reach another instance behind a load balancer. If you replace instances one at a time, run the command after the last old one has stopped. A connector that runs elsewhere and has not sent anything yet is not reported.

Monitor readiness, connector logs, and catalog freshness. Back up Postgres and retain the manifest revision and image digest. Follow [Releases and upgrades](/start/versions/#verify-an-upgrade) to rehearse rollback.

If readiness fails or catalog data is missing, start with [portal troubleshooting](/start/troubleshooting/#running-a-portal). For a parent portal, also check [child access and runners](/operators/federate-actions/#configure-a-shared-parent). If your readers need a saved snapshot, see [static report hosting](/operators/publish/).

## Plan instances and restarts

Through release 0.19, run a portal that runs connectors as one instance. Those releases keep connector commands, sync cursors and the connector processes they supervise in the memory of one instance. Set your platform's minimum and maximum instance count to 1. From 0.20, you can [run several instances](/operators/instances/) with one shared Postgres database.

Keep CPU allocated between requests (on Cloud Run, instance-based billing) so syncs and action checks keep running.

Actions are safe on several instances that share one database. Postgres records each run before it starts and lets one instance at a time change it, so a confirmation token starts one run and two approvals cannot both complete it.

When a portal has one instance, a restart affects work in progress as follows.

| Work | After a restart |
|---|---|
| Queued or running connector commands | Forgotten. Each connector runs a full sync when it registers again. Request any refresh that was in progress again |
| An action waiting for approval | Kept. Approvers can still approve or reject it |
| An action that continues after its executor returns, such as a CI workflow or a connector run that reports a record to track | Kept. The portal checks its status again until it finishes |
| Any other action in flight, such as a `command` executor or a connector run still waiting for its answer | Failed with its effect unknown. Seikika does not run it again |

Before you run a failed action again, check its target entity to see whether the effect happened. Long or multi-step work belongs in an executor that can resume on its own, such as a CI workflow.
