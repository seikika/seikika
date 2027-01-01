---
title: Run several instances
description: Keep a portal available through crashes and upgrades by running several instances on one Postgres database.
availability:
  requires: [several-instances]
---

What happens to a request when you restart the portal to install an upgrade? With two or more instances behind a load balancer, another instance can serve it. The instances coordinate through one Postgres database.

You need a [deployed portal](/operators/deploy/) with Postgres and a load balancer that checks `/readyz`. To rehearse first, start the [example for Docker Compose and Kubernetes](https://github.com/seikika/seikika/tree/main/examples/high-availability).

## How the instances share work

Every instance serves reads and actions. One instance, the leader, also runs the connectors. If the leader stops, another instance takes over.

| Event | Readers | Connectors |
|---|---|---|
| An instance crashes | Requests it was answering fail. The load balancer sends new ones to the others | If it was the leader, they pause for about 10 seconds |
| An instance is stopped or upgraded | No interruption | They move in under a second |

More instances serve more readers. They do not make a sync faster, because one instance runs all the connectors.

## Configure the instances

1. Give every instance the same image, manifest and secrets, and the same authentication settings. A portal that signs [federated requests](/operators/federate-actions/) needs the same `federation.signingKey` on each.
2. Set the same `SEIKIKA_CONNECTORS` value on every instance, or leave it unset.
3. Send traffic only to instances whose `/readyz` returns 200. Use `/healthz` to decide whether to restart one.
4. Keep CPU allocated between requests, because the leader works in the background.
5. Allow for each instance's database connections. Each one can open up to twice `SEIKIKA_POSTGRES_MAX_CONNECTIONS`, which is 10 by default, and 2 more for reads. Its OpenFGA can open 10 more, or the number in `OPENFGA_DATASTORE_MAX_OPEN_CONNS`. With the defaults that is 32 for each instance, and an upgrade runs one instance more. A Postgres with default settings accepts 97.

A connector that runs outside the portal can use the load balancer's address. Each of its requests can reach a different instance.

## Set the stop time

An instance that receives SIGTERM reports that it is not ready and refuses new actions with HTTP 503. It answers the requests that arrive meanwhile and asks clients to open a new connection.

It waits for the actions it is running, then hands the connectors over, answers what is left and exits. It waits up to `SEIKIKA_SHUTDOWN_GRACE_SECONDS`, which is 8 by default. The exit can take up to 4 seconds longer, for example when a disk is stalled or a secret store does not answer.

Set your platform to wait longer than that before it kills the process. On Kubernetes, `terminationGracePeriodSeconds` must cover the `preStop` delay, the grace period and a few seconds more.

An action that runs longer than the grace period is stopped, and its effect is unknown. Run long work in an executor that continues on its own, such as a CI workflow.

## Upgrade

Replace instances one at a time, and wait for each new one to be ready. Two cases need another step. [Back up first, and know how to go back](/operators/recover/)

| Upgrade | What to do |
|---|---|
| The first one from release 0.19 or earlier | Stop the old instance before you start the new ones. The old release does not check which instance runs the connectors |
| One that goes back to an earlier manifest or access model | Set `SEIKIKA_REPLACES_POLICY` on the new instances. In 0.20 and earlier, any change needs it. [Roll out a shared policy](/operators/access/#roll-out-a-shared-policy-on-postgres) |

With a changed manifest, the old instances stop being ready as soon as the first new one is. Readers can see HTTP 503 until the load balancer notices.

## Know what happens to work in progress

| Work | When its instance dies |
|---|---|
| A sync or refresh | Another instance runs it again |
| Work that a connector outside the portal is doing | It continues, and the connector reports to another instance |
| An action waiting for approval | Kept |
| An action that continues outside the portal, such as a CI workflow | Kept. Another instance checks its status |
| Any other action in progress | Failed with its effect unknown. Seikika does not run it again unless the connector declares that repeating it is safe |

Before you run a failed action again, check its target to see whether the effect happened.

## Verify the setup

Ask which instance runs the connectors. Set `PORTAL_URL` to the load balancer's address and `SEIKIKA_TOKEN` to the token of a portal administrator.

```bash
curl -fsS -H "Authorization: Bearer $SEIKIKA_TOKEN" "$PORTAL_URL/v1/connectors"
```

`control.leader` names the instance that runs the connectors, and `control.instance` the one that answered. Stop the leader, then repeat the request. `control.leader` should change, and `/readyz` should keep returning 200 through the load balancer.

If `control.leader` stays empty, check the logs for database errors and compare each instance's manifest. An instance runs connectors only when its manifest is the one the portal is serving.

If a connector has not read its source, `failed_reads` in the same response shows the error and when the next attempt is due.

## Know the limits

- Without Postgres, run one instance. This includes a portal that stores its actions in files.
- The portal needs its database. Use one with a standby, or a database failure stops every instance. [What happens during an outage](/operators/recover/#what-the-portal-does-during-an-outage)
