# seikika-connector-federation

A tool in the box that finds the child portals a parent portal federates. It reads them in one of
three modes: child manifests in a checkout (`portals`), repositories it clones and keeps at their
branch (`git`), or one GitHub organization through the REST API, without a checkout
(`githubOrg`). It was part of `seikika-connector-workspace` until
[workspace-debundling.md](../../docs/design/workspace-debundling.md) moved it here.

This connector brings data from its source into a Seikika portal. Use the binary
with the matching Seikika release or build both from the same source checkout.

## Use the connector

A parent portal that lists `federation.children` declares it for you. To inventory an
organization, declare it with `package: builtin:federation`:

| Key | Meaning |
| --- | --- |
| `root` | The parent checkout. Default `.` |
| `exclude` | Globs never read by the `portals` walk |
| `portals` | Globs of child manifests, such as `*/.seikika/seikika.yaml`: one `portal` record each |
| `git` | `[{key, url, branch}]`: each repository is cloned into `<root>/<key>` and read as a `portal` record |
| `githubOrg` | `{organization, publicOnly?, workflows?, reports?, token?, app?}`: one `federated-repo` record per visible repository, and with `workflows`, one `federated-workflow` record per workflow, audited offline by zizmor |

Only the `githubOrg` mode uses the network. Seikika passes a GitHub token only to a connector whose
package is `builtin:federation`.

```sh
seikika connector drive --kinds federated-repo \
  --config '{"githubOrg":{"organization":"acme","publicOnly":true}}' -- seikika-connector-federation
```

- [Install Seikika and connectors](https://seikika.com/start/install/)
- [Connect a child portal to its parent](https://seikika.com/connectors/federation/)
- [Connector source and tests](https://github.com/seikika/seikika/tree/main/crates/seikika-connector-federation/src)
