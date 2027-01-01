---
title: Refresh an entity
description: Ask a connector to read one entity again and check the resulting catalog snapshot.
sidebar:
  order: 4
---

You've fixed a problem in the repository but the catalog still shows the old result. Request a **refresh** for the affected entity. Seikika asks each connector that supports a targeted read for the latest facts, then waits for a snapshot that includes them.

## Try a refresh in a practice repository

You need an [installed CLI and connectors](/start/install/) and the practice repository from [Quickstart](/start/quickstart/). Finish the quickstart so `portal.md` exists and the link in `README.md` works.

In your first terminal, start a local portal from `seikika-practice`. This reads the checkout through the workspace connector.

```bash
seikika serve .seikika --listen 127.0.0.1:8080
```

In a second terminal with Seikika on `PATH`, enter the same practice repository. Check the current document, move its linked file, and ask the connector to read the document again.

```bash
url=http://127.0.0.1:8080
seikika get doc:README.md --url "$url" --as alice --fields brokenLinks -o json
mv portal.md moved-portal.md
seikika refresh doc:README.md --url "$url" --as alice -o json
seikika get doc:README.md --url "$url" --as alice --fields brokenLinks -o json
```

The first read shows an empty `brokenLinks` list. The refresh output lists a succeeded connector command and a new snapshot. The second read lists `portal.md`. Its provenance identifies the workspace connector as the source of the field.

Restore the link and refresh once more.

```bash
mv moved-portal.md portal.md
seikika refresh doc:README.md --url "$url" --as alice
```

Press **Ctrl+C** in the first terminal to stop the portal.

## Refresh a shared catalog

Use your portal's URL and credentials. Refresh only the entity you need and compare the before and after snapshots. To check which connector supplied a field, use `seikika get ENTITY_ID -o json` and inspect `provenance`. Replace `ENTITY_ID` with the entity you are checking.

If the refresh fails with `not-refreshable`, the connector cannot read one entity on its own. That is always so in a portal that reads `catalog-info.yaml` files directly. Wait for its next read, or ask the operator whether a connector for this entity supports a targeted refresh and is registered. If you lack `can_refresh`, ask the operator to check the portal's [permissions](/operators/access/). A successful refresh can leave a field unchanged when the source has the same value.

Check that each command says `succeeded`. In the Next edition, a failed command prints `not refreshed`, or `refreshed only in part` when another connector succeeded or one could read only some of it, and exits with status 1.

An administrator also sees the reason. It waits up to 45 seconds. If it prints `still refreshing`, `not visible yet` or `outcome unknown`, it also exits with status 1, but the new data may still arrive, so look at the entity again before you repeat the refresh.

Up to 0.20 it prints `no field changed` and exits with status 0, so use `-o json` there and read `commands[].errors`. A refresh does not remove an entity that its source no longer has. The next full read does.

See [snapshot reads](/users/api/#snapshots-and-errors) to make a later HTTP read wait for a particular snapshot.
