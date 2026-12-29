---
title: Worked example — Sync an application that drifted
description: "A platform engineer finds an Argo CD application out of sync and syncs it with a verified result."
sidebar:
  label: Worked example
  order: 3
---

Before a release, a platform engineer checks which Argo CD applications run the revision that Git declares. One application is OutOfSync and its last sync was terminated. Should they sync it from the portal, and how will they know it worked?

## What the operator connects

The operator gives the connector the Argo CD API URL and a token that may read and sync the applications. The example portal maps each `argocd-application` record to an Application entity, scores it on the Delivery scorecard, and offers the `sync` action. [Configuration reference](/connectors/argocd/reference/) · [Example manifest](https://github.com/seikika/seikika/blob/main/examples/argocd/seikika.yaml)

## Read the result

From the Seikika source checkout, replay the fixture. It holds two records the connector read from Argo CD 2.6.15 in a local k3s cluster, with the repository URL replaced by an example one. It needs no Argo CD.

```sh
seikika report examples/argocd --fixtures -o html --out argocd-report.html
```

Open the report, choose **guestbook** under Application, and open **Delivery**. It fails **In sync** and **Last sync succeeded** and passes **Healthy**. The cluster runs an older revision, and the last sync was terminated before it finished. **billing** reaches silver, because automated sync keeps it Synced.

![The guestbook application's Delivery scorecard in the Seikika fixture report: In sync and Last sync succeeded fail, Healthy passes](/connectors/screens/argocd.png)

## Sync it and check the outcome

Run the action against a real Argo CD, or against the stand-in the connector's tests use. With no `ARGOCD_URL`, the acceptance script starts the stand-in, runs the conformance kit, then previews, runs and verifies a sync through `seikika run`. Build the workspace first with `cargo build`.

```sh
scripts/argocd-acceptance.sh
```

Success ends with a line such as `ok: run_… synced argocd:argocd/guestbook to 2222…`. To use your own Argo CD, set `ARGOCD_URL`, `ARGOCD_TOKEN` and `ARGOCD_APP` (as `namespace/name`); the sync changes that application's cluster resources.

To run it by hand against your own Argo CD, name the example portal and set its address and token. The preview lists the effects and any blockers, and prints a confirm token. The second command changes the cluster.

```sh
export ARGOCD_URL=https://argocd.example.com
export SEIKIKA_SECRET_ARGOCD_TOKEN=<argocd-token>
seikika run sync --portal examples/argocd --entity application:argocd.guestbook -o json
seikika run sync --portal examples/argocd --entity application:argocd.guestbook \
  --confirm <token> --wait -o json
```

The run's `state` is `succeeded` only when Argo CD finished the sync and the refreshed application reports Synced at the revision the sync produced: `verification.held` is true and `held_before` false. If Argo CD fails the sync, `state` is `failed` and `error` carries Argo CD's message, such as a manifest the API server rejected. Fix the manifest in git and sync again.

[Acceptance script](https://github.com/seikika/seikika/blob/main/scripts/argocd-acceptance.sh) · [Connector overview](/connectors/argocd/)
