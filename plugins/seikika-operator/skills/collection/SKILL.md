---
name: collection
description: Reads named software inventory collections from a served Seikika portal. Use when an operator needs the assets in a published view, including unscored members of different kinds.
---

# Read a catalog collection

1. Run `seikika collection -o json` to discover the published names and each visible member count. Supply `--url` for a remote portal.
2. Run `seikika collection NAME --limit 100 -o json`. Read the concrete IDs in `collection.members`. Use `seikika get ID` for an asset’s visible fields.
3. If `next` contains an ID, supply it as `--after` and pass the returned `snapshot` as `--snapshot`. A snapshot conflict means the roster changed. Restart at its first page.

For example, list collections on the configured portal, then read the first page of `software`:

```sh
seikika collection -o json
seikika collection software --limit 100 -o json
```

Prerequisite: the portal must be serving the catalog and the reader must have access. Exit 0 returns the requested page, including an empty collection. Exit 1 reports a refused read or unknown collection. Exit 2 reports a connection or authentication failure. On error, report the read as failed instead of reporting an empty inventory.
