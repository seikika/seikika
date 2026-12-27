# Seikika Helm chart

Runs a portal on Kubernetes with two instances, rolling upgrades and your own Postgres database.
[Install a portal with it](https://seikika.com/next/operators/deploy-kubernetes/)

```sh
helm install seikika oci://ghcr.io/seikika/charts/seikika --version <version> \
  --namespace portal --values values.yaml --wait
```

Chart X.Y.Z installs Seikika X.Y.Z. From a checkout, use this directory and set `image.tag`.
[`values.yaml`](values.yaml) describes every setting, and `values.schema.json` refuses a misspelled one.

| Setting | Why you would change it |
| --- | --- |
| `existingSecret` | Required. The Secret with `DATABASE_URL` and the credentials |
| `image`, or `portal.files` | Where your portal comes from |
| `ingress` or `httpRoute` | Reach the portal from outside the cluster |
| `portal.replacesPolicy` | Approve a changed manifest or access model |
| `networkPolicy`, `serviceMonitor` | Limit who can connect, and scrape metrics |

The chart leaves out a database on purpose: a database inside the release would go with it.

[`rehearse.py`](../../experiments/deployment/README.md) installs the chart on a cluster of three nodes,
changes it under traffic and takes a node away.
