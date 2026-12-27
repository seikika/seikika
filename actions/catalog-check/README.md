# Check catalog files

[Check catalog files before they are merged](https://seikika.com/operators/ci/).

One step that fails a pull request when merging it would remove an entry from the portal, keep
one from changing, or give one to somebody by mistake. It names the file and the reason, in the
words of the portal's log and alerts. It needs Seikika 0.21 or later and a checkout on a Linux or
macOS runner.

```yaml
permissions: {contents: read}
steps:
  - uses: actions/checkout@v7
  - uses: seikika/seikika/actions/catalog-check@v0.21.0
    with: {seikika-version: 0.21.0}
```

| Input | Default | Meaning |
|---|---|---|
| `seikika-version` | | Published version to download and verify. Pass this or `seikika-dir` |
| `seikika-dir` | | Directory holding an existing `seikika` |
| `working-directory` | `.` | Checkout to check |
| `paths` | `catalog-info.yaml` | Catalog files, one path or pattern per line, as in `paths` of the connector |
| `org` | `false` | `true` when the connector's `orgFrom` names this repository |
| `name` | Name on GitHub | The repository's name in the portal |
| `deployment` | `default` | `deployment` of the connector |
| `portal-url`, `portal-token` | | A running portal and a token with the `read` scope. With them the check also knows the other repositories and the groups that exist |

The action is a thin wrapper around `seikika catalog check`, which works the same way in other CI
systems and on your own machine. It fetches the commits that the checkout left out, so that it can
compare with the commit before the pull request.
[What fails, and how to remove an entry on purpose](https://seikika.com/next/operators/catalog-files/#6-check-files-before-they-are-merged)
