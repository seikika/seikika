---
title: Deploy a portal on Kubernetes
description: Install a portal with the Helm chart, put it behind HTTPS, change it without downtime, and remove it.
availability:
  requires: [helm-chart]
---

The Helm chart puts two portal instances behind a Kubernetes Service. During an upgrade it starts each replacement before stopping the old instance. You supply the database, so removing the chart leaves your data in place.

You need:

- Kubernetes 1.27 or later, and Helm 3.8 or later
- a Postgres database that the cluster can reach, and that accepts at least 96 connections
- a portal that passes `seikika validate` and `seikika test`, with an [access model](/operators/access/#configure-permissions)
- a host name for the portal, with a certificate

## Give the cluster your portal

Choose one of two ways.

**In an image.** This suits any portal, and each release of it has its own tag. Build it, and push it to your registry:

```dockerfile
FROM ghcr.io/seikika/seikika:<version>
COPY --chown=65532:65532 portal/ /portal/
```

The image already has Seikika's own connectors. If the portal includes packages or connectors from elsewhere, add `RUN seikika install /portal --frozen` and `RUN seikika doctor /portal`.

**In the values.** This needs no registry of your own, and suits a portal of a few files, up to 1 MiB in total. Give each file its path in the portal directory:

```sh
helm install … \
  --set-file 'portal.files.seikika\.yaml=portal/seikika.yaml' \
  --set-file 'portal.files.authz/model\.fga=portal/authz/model.fga'
```

## Create the secret

Put the database URL and the credentials in one Secret. The chart reads its name, and never a credential itself.

```sh
kubectl create namespace portal
kubectl -n portal create secret generic portal-secrets \
  --from-literal=DATABASE_URL="$DATABASE_URL" \
  --from-literal=SEIKIKA_PATS="operator=$PORTAL_TOKEN"
```

Every key becomes an environment variable. Add the connectors' credentials as `SEIKIKA_SECRET_<NAME>`, and for browser sign-in `SEIKIKA_OIDC_CLIENT_SECRET`. A tool such as External Secrets or Sealed Secrets can create the same Secret.

## Install the chart

Write the settings to `values.yaml`:

```yaml
image:
  repository: registry.example.com/portal
  tag: "1"
existingSecret: portal-secrets
env:
  SEIKIKA_AUTH_MODE: token
ingress:
  enabled: true
  className: nginx
  host: portal.example.com
  tlsSecret: portal-tls
```

`portal-tls` is a Secret with the certificate of `portal.example.com`. You can create it with `kubectl create secret tls`, or let cert-manager create it by adding its annotation under `ingress.annotations`. If your cluster uses the Gateway API, set `httpRoute` instead of `ingress`.

```sh
chart=oci://ghcr.io/seikika/charts/seikika
helm -n portal install seikika $chart --version <version> -f values.yaml --wait
helm -n portal test seikika
```

`helm test` asks the portal through its Service whether it serves a catalog. It ends with `Phase: Succeeded`. Then read an entity you know at `https://portal.example.com`, once as someone who may see it and once without signing in.

For [browser sign-in](/operators/browser-sign-in/), put `SEIKIKA_AUTH_MODE`, `SEIKIKA_ISSUER`, `SEIKIKA_PUBLIC_URL` and `SEIKIKA_OIDC_CLIENT_ID` under `env`.

### If the database uses a private certificate authority

The portal checks the database's certificate unless the URL says otherwise. Mount the authority's certificate and name it in the URL:

```yaml
extraVolumes:
  - {name: postgres-ca, configMap: {name: postgres-ca}}
extraVolumeMounts:
  - {name: postgres-ca, mountPath: /etc/postgres-ca, readOnly: true}
```

```text
postgres://seikika:…@db.example.com:5432/seikika?sslmode=verify-full&sslrootcert=/etc/postgres-ca/ca.crt
```

## Limit what can reach it

The pods pass the `restricted` Pod Security Standard. They run without root, with a read-only file system, and without a token for the cluster.

- **Other pods.** Set `networkPolicy.enabled: true`, and list the ingress controller's namespace under `networkPolicy.from`. If you use `helm test`, also allow pods with the label `app.kubernetes.io/component: test`.
- **Metrics.** `/metrics` needs no sign-in and answers on the portal's port. Refuse that path at the ingress controller. Prometheus can scrape the pods: set `serviceMonitor.enabled: true` for the Prometheus Operator.
- **A cluster that the portal reads.** To let the [Kubernetes connector](/operators/kubernetes/) use the pod's own account, install the portal in the `seikika` namespace, where that guide's role file creates the account. Then set `serviceAccount.create: false`, `serviceAccount.name: seikika-reader` and `serviceAccount.automountToken: true`.

## Upgrade Seikika

[Back up the database](/operators/recover/#back-up-the-database). Then change the version of the image and of the chart, and run:

```sh
helm -n portal upgrade seikika $chart --version <version> -f values.yaml --wait
```

`helm -n portal rollback seikika` goes back. [Which releases you can go back to](/operators/recover/#upgrade-and-roll-back)

## Change the portal

A changed manifest or access model can change who sees what, so the portal asks for your approval. Read the policy it serves now, and name it in the upgrade:

```sh
active=$(curl -fsS -H "Authorization: Bearer $PORTAL_TOKEN" \
  https://portal.example.com/v1/snapshot | jq -r .manifest_hash)
helm -n portal upgrade seikika $chart --version <version> -f values.yaml \
  --set portal.replacesPolicy="$active" --wait
```

Without the approval, the new instance does not get ready and its log explains why. The old instances keep serving.

During an approved change, readers can get HTTP 503 for about three seconds, because the old instances stop answering once the new policy is active. A change of only the image or the settings has no such gap.

## Change a credential

Pods read the Secret when they start. After you change it, run `kubectl -n portal rollout restart deployment/seikika`. The old instances serve until the new ones are ready, so keep the old credential valid until the rollout ends.

## Know what an outage looks like

We measured these with six clients that read through the ingress. [Method, and every result](https://github.com/seikika/seikika/blob/main/experiments/deployment/RESULTS.md)

| Event | What readers saw |
|---|---|
| New image, or rollback | No failed read |
| A node is drained | No failed read |
| An instance crashes | Some reads failed for about a second |
| A node loses power | Some reads failed for about a minute, until Kubernetes noticed |
| The database is away for 35 seconds | HTTP 503 until it was back. No pod restarted |

## Fix an installation that does not get ready

Look at the log first: `kubectl -n portal logs deployment/seikika`.

| What you see | What to do |
|---|---|
| `existingSecret is required` | Create the Secret, and set `existingSecret` to its name |
| `CreateContainerConfigError` on the pod | The Secret has another name, or is in another namespace |
| `error: Postgres: …` in the log | Check `DATABASE_URL`, and that the cluster can reach the database |
| `policy-not-approved` from `/readyz` | [Approve the change](#change-the-portal) |
| `additional properties … not allowed` from Helm | A value is misspelled. `helm show values $chart` lists them all |

## Remove the portal

```sh
helm -n portal uninstall seikika
```

This removes everything the chart created. The database and your Secret stay, so the same values install the same portal again. To delete the data too, drop the database.
