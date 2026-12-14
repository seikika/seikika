# seikika-connector-argocd

[Import an Argo CD application and inspect sync status](https://seikika.com/connectors/argocd/).

A tool in the box that reads Argo CD applications and syncs one as a previewed, verified action. The portal passes `url`, optional `token`, `publicUrl` and `projects` in `SEIKIKA_CONNECTOR_CONFIG`.

- `argocd-application` reports one Argo CD `Application`: sync and health status, source, destination and last operation.
- `argocd-sync` reports one sync a Seikika run started, until Argo CD ends it `succeeded`, `failed` or `cancelled`.
- The `sync` action previews an `update` effect, and a `delete` effect with `prune`. It starts the sync with the run id in the operation's `info`, and Seikika tracks the `argocd-sync` record before it verifies the application.

Run `scripts/argocd-acceptance.sh` for the conformance kit and a verified sync through `seikika run`, against the test suite's stand-in Argo CD or, with `ARGOCD_URL` and `ARGOCD_TOKEN`, a real one. [Example portal](../../examples/argocd/seikika.yaml)

[Operator guide](https://seikika.com/connectors/argocd/)
