---
title: Back up, restore and upgrade a portal
description: Back up and restore a shared portal, roll back an upgrade and check what still works during a Postgres or OpenFGA outage.
availability:
  requires: [portal-recovery]
---

Try restoring a backup in an isolated test environment before you need it in production. Can you sign in, find a service you know and see who owns it?

Postgres holds the catalog inputs, access token hashes, sessions, notifications and the permissions that OpenFGA reads. You'll also need the matching portal configuration, software and secrets. The portal can store action runs in Postgres or in files. Check which one you use before you schedule backups.

You need a [deployed portal](/operators/deploy/) with Postgres, a role that can create a database, and `pg_dump` and `pg_restore` of the server’s version or newer.

## Back up the database

Take a backup on a schedule. The portal can keep serving and accepting writes meanwhile.

```sh
pg_dump --format=custom --file=portal.dump "$DATABASE_URL"
```

Keep track of what goes with each database backup.

- The revision of the portal’s manifest and packages, and the image digest or CLI version that serves it.
- The secrets and environment variables of the service.
- The directory with action runs, if the portal stores its actions in files.

The backup contains catalog data, hashes of access tokens and possibly personal data. Limit who can read it as you do for the database. If your provider takes snapshots of the whole database, those work too.

## Restore it

1. Stop every instance that uses the old database, so that nothing is written there any more.
2. Create an empty database and restore the backup into it.

   ```sh
   createdb --maintenance-db="$ADMIN_URL" portal_restored
   pg_restore --exit-on-error --dbname="$RESTORED_URL" portal.dump
   ```

3. Start one instance with `DATABASE_URL` set to the restored database, and the same manifest, version and secrets.
4. Wait for `/readyz` to return 200. Then read an entity you know, once with an access token that was created before the backup and once as someone who may not see it.
5. Start the other instances and send traffic to them.

Connectors read their sources again to refresh the catalog. Restoring the database loses changes made there after the backup, including values set in the portal, new access tokens, notifications and action records.

Before you repeat an action, check its target. For example, if someone requested a new repository after the backup, check whether the repository exists. Restoring the portal can erase the record of the request even though the repository is still there.

A parent portal that already read a newer report keeps showing that one until this portal has published more versions than it had before. [How a parent compares versions](https://github.com/seikika/seikika/blob/main/docs/design/federated-storage.md)

When you rehearse the restore, record how long it takes. Include the access checks in step 4.

## Upgrade and roll back

Start the new version against the same database. It updates the schema and becomes ready without another setting. An earlier manifest or access model, and in 0.20 and earlier any changed one, needs [an approval](/operators/access/#roll-out-a-shared-policy-on-postgres). From 0.19 or earlier, [stop the old instance first](/operators/instances/#upgrade).

To go back to 0.19, which records the policy in another way, approve the replacement:

1. Copy `manifest_hash` from `GET /v1/snapshot` of the running portal.
2. Stop every newer instance. A newer one that keeps running, or restarts, can take the policy back and leave 0.19 not ready.
3. Start the 0.19 instances with `SEIKIKA_REPLACES_POLICY` set to that value. They work with the newer schema.
4. Check `/readyz`, then remove the setting.

Go back only to a release whose notes do not rule it out, and keep the backup from before the upgrade until you have decided to stay.

## What the portal does during an outage

| What is away | Requests | Afterwards |
|---|---|---|
| Postgres does not answer | HTTP 503 with a `Retry-After` header. `/readyz` returns 503, `/healthz` 200 | The portal continues by itself. Do not restart it |
| The host of Postgres is lost and its connections stay open without an answer | The same. Work that waits for an answer is given up after a few seconds | The portal connects again to the address in `DATABASE_URL`. Whether a change that was being stored then was kept is not known, so its sender gets an error and sends it again |
| Postgres accepts no writes, as during a failover or with a full disk | Reads continue. A write gets HTTP 503. Connectors send their records again | The same |
| OpenFGA stops | The portal starts it again. Until then, a request that needs it gets HTTP 503 `authz-unavailable` | The same |
| A synchronous standby is away, so Postgres does not confirm changes | Reads continue. A write gets HTTP 503 within about 30 seconds. Its change may still be stored later. An action refused this way does not start: look for the run named in the answer. It may appear later, as failed or waiting for approval | Start the standby again, or remove it from `synchronous_standby_names`. Connectors send their records again |
| A client stops in the middle of a request | Its connection is closed after 30 seconds. Other requests are not affected | |

A 503 means that the same request can be sent again. The cause is in the portal’s log.

## How much history the database keeps

The portal keeps the newest 500 input versions and the newest 500 snapshot summaries, and removes older ones as it works. These rows say when the catalog changed. Entities, values, action runs and notifications are not affected.

What each entity scored is kept by day for 400 days, one row for each day on which it changed. Set `history: {days: 90}` in the manifest to keep less, up to 1100 to keep more, or 0 to record nothing. An entity that leaves the catalog leaves the charts at once and the database after that time.
