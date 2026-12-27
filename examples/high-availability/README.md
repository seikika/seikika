# Run a portal on several instances

Three instances of one portal share a Postgres database. All of them serve the catalog. One of them runs the connectors, and another takes over when it stops. [How instances share connector work](../../docs/design/connector-control.md#9-several-instances)

Use the example to rehearse a crash and an upgrade before you deploy your own portal. It reads two catalog files from this directory, so it needs no account.

You need Docker with Compose 2.24 or later, `curl`, `jq` and `openssl`. You also need a Seikika release later than 0.18, because earlier releases run connectors on one instance only.

## Start three instances

From this directory, set `SEIKIKA_IMAGE` to the release's image and write a `.env` file with a practice token.

```sh
SEIKIKA_IMAGE=ghcr.io/seikika/seikika:<version>
echo "SEIKIKA_IMAGE=$SEIKIKA_IMAGE" > .env
echo "PORTAL_TOKEN=tbx_$(openssl rand -hex 24)" >> .env
docker compose up --detach
```

Ask which instance runs the connectors.

```sh
. ./.env
control() {
  curl -s -H "Authorization: Bearer $PORTAL_TOKEN" \
    http://127.0.0.1:8080/v1/connectors | jq .control
}
control
```

`instance` is the container that answered, and changes from one request to the next. `leader` is the one that runs the connectors, and stays the same. Each starts with a container ID.

If `jq` reports an error, the first instance is still starting. Try again after a few seconds.

## Crash the leader

```sh
docker kill "$(control | jq -r '.leader | split("/")[0]')"
control
```

Reads keep working. `leader` names another container within about 12 seconds. Run `docker compose up --detach` to start the killed container again.

## Stop the leader

```sh
docker stop "$(control | jq -r '.leader | split("/")[0]')"
control
```

The instance finishes what it is running and hands over. `leader` has changed by the time `docker stop` returns.

Remove everything, including the database, with `docker compose down --volumes`.

## Run it on Kubernetes

For your own portal, use the [Helm chart](../../charts/seikika/README.md). To see what it comes down to,
[`kubernetes.yaml`](kubernetes.yaml) has a Deployment with three replicas, a Service and a PodDisruptionBudget. It needs a Postgres database that the cluster can reach. Use a managed database or an operator with failover, because these files do not replicate the database.

1. Build an image that holds your portal, and push it to your registry. Copy the digest of the release from its [image page](https://github.com/seikika/seikika/pkgs/container/seikika). Set `image` in `kubernetes.yaml` to the name of your image.

   ```dockerfile
   FROM ghcr.io/seikika/seikika:<version>@sha256:<digest>
   COPY portal/ /portal/
   ```

2. Create the secret, with your database URL and the token from `.env`.

   ```sh
   kubectl create secret generic seikika \
     --from-literal=DATABASE_URL="$DATABASE_URL" \
     --from-literal=SEIKIKA_PATS="operator=$PORTAL_TOKEN"
   ```

3. Apply the file and wait for the rollout.

   ```sh
   kubectl apply -f kubernetes.yaml
   kubectl rollout status deployment/seikika
   ```

To upgrade Seikika without changing the portal, set the new image. Kubernetes replaces one instance at a time, and each new one must be ready before an old one stops. To change the portal's manifest or access model, follow [the policy rollout](../../npm/site/src/content/docs/operators/access.md#roll-out-a-shared-policy-on-postgres) as well.

## What was measured

Both files ran on 2026-12-25 while four clients read one entity. [Method and limits](../../docs/research-log/2026-12-25-several-portal-instances-under-traffic-on-compose-and-kubernetes.md)

| Event | Reads that failed | Another instance ran the connectors after |
|---|---|---|
| Leader killed, Docker Compose | 0 of 1,834 | About 10 seconds |
| Leader stopped, Docker Compose | 0 of 808 | Under 1 second |
| Rolling update, Kubernetes | 0 of 5,577 | Under 1 second |
| Leader killed, Kubernetes | 8 of 2,014 | About 10 seconds |
| Rolling update with a changed portal, Kubernetes | 84 of 4,357 | Under 1 second |

A killed pod resets its open connections, and a Kubernetes Service does not retry them. HAProxy in the Compose example retries a connection that failed. In the last row, instances with the old portal answered HTTP 503 until the Service stopped using them.

## Check a change

After you edit the portal or the Compose file, check both before you start them.

```sh
seikika validate portal
docker compose config --quiet
```

Continuous integration does not run these files. It runs the same takeover and rollout with three local processes in [`connector-ha-acceptance.py`](../../scripts/connector-ha-acceptance.py), including actions in progress.
