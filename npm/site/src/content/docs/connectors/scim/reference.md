---
title: SCIM connector configuration
description: Settings, defaults, permissions and operating limits for the SCIM connector.
sidebar:
  label: Configuration
  order: 2
---

Configure the remote provisioning service and the portal separately. [Connector overview](/connectors/scim/) · [Worked example](/connectors/scim/example/)

## Settings

| Setting | Default or requirement | How to use it |
| --- | --- | --- |
| `--seikika` | Required URL | Portal base URL reachable from the provisioning process. |
| `--listen` | `127.0.0.1:9100` | Listener address and port. Give the provider an HTTPS proxy URL ending in `/scim/v2`. |
| `--connector` | `idp` | Must match the manifest connector name and the name in the portal’s token map. |
| `--remove-unprovisioned` | Off | From release 0.21. Start once with it after an upgrade, when the provider has sent everyone again. It removes users and groups that the provider did not send. |
| `SEIKIKA_SCIM_TOKEN` | Required for a shared listener | The connector checks this bearer token on each provisioning read and write. |
| `--allow-unauthenticated-loopback` | Off | A local demo can use this flag with a loopback listener and no provisioning token. |
| `SEIKIKA_CONNECTOR_TOKEN` | Unset | Connector-to-portal ingest token. Set to the secret registered under the connector name. |
| `SEIKIKA_CONNECTOR_TOKENS` | Portal setting | Register the ingest credential as `idp=<ingest-token>` on the portal. |

Configure the binary and the two ends of the provisioning connection. The manifest selects `runtime: remote` and declares `user` and `group`. The SCIM connector has no manifest-specific `config` keys.

## Set up provisioning

You need a running portal, the `seikika-connector-scim` binary at the same version as the portal, and an identity provider that can send resource requests to a SCIM 2.0 endpoint. You also need two secrets, one for each connection. [Install a connector](/start/install/#install-a-connector) · [Deploy and operate a portal](/operators/deploy/)

Add this entry to the `connectors` list in the portal's `seikika.yaml`. Add mappings for the `user` and `group` records your portal uses.

```yaml
connectors:
  - name: idp
    package: builtin:scim
    runtime: remote
    records: [user, group]
```

1. On the portal server, set `SEIKIKA_CONNECTOR_TOKENS` to include `idp=<ingest-token>`. Replace the placeholder with a secret. Set `SEIKIKA_CONNECTOR_TOKEN` in the SCIM process to the same secret. The connector uses this token when it sends records to the portal.
2. Set `SEIKIKA_SCIM_TOKEN` in the SCIM process to a separate secret. Give that value to your identity provider as its provisioning bearer token. Keep both values in the service's secret configuration.
3. Start the connector. The example assumes the portal is on the same host at port 8080. Set `--seikika` to the URL the connector can reach. The `--connector` value must match the manifest name.

```bash
seikika-connector-scim \
  --seikika http://127.0.0.1:8080 \
  --listen 127.0.0.1:9100 \
  --connector idp
```

Expose the connector to your identity provider through an HTTPS proxy that enforces the provider's bearer token on every request. Forward the bearer token to the connector. Keep the internal listener on loopback when the proxy runs on that host. Set the provider's provisioning base URL to the proxy URL with `/scim/v2` appended. Start with test users and groups. [Sample user and group mappings](https://github.com/seikika/seikika/blob/main/examples/reference-portal/seikika.yaml)

## Check a membership change

1. Provision one test user and one group containing that user. Provision the user first so the connector can resolve the group's member ID.
2. Read the mapped test user and group from the portal. Check the user's login and the group's membership list.
3. Remove the member through your identity provider and read the group again. If membership controls access, check that the user loses the access granted by that group.

| Record kind | Data it contains |
|---|---|
| `user` | Login, display name, and email. From release 0.21, also `externalId`, `title` and `department` when the provider sends them |
| `group` | Slug, display name, member logins, and optional parent and GitHub team. The provider sends `slug`, `parent` and `githubTeam` in the extension `urn:ietf:params:scim:schemas:extension:seikika:2.0:Group`. Without `slug`, it is the lowercase display name with hyphens for spaces. From release 0.21, also `externalId`, and `memberGroups` with the slugs of groups that belong to the group |

A User record carries the login, name and first email address. From release 0.20, a user sent with `active: false`, or deleted, leaves the portal and every group that lists them. Before, only a group update took them out of a group.

SCIM is push-only. The provider sends changes and deletes, so resync and refresh commands are unavailable.

### From release 0.21

The connector accepts what [Entra ID and Okta send](https://seikika.com/next/operators/provisioning/). It keeps its state in the portal, so a restart loses nothing.

| Request | Support |
|---|---|
| `POST`, `PUT`, `PATCH` and `DELETE` on `/Users` and `/Groups` | A successful answer means the portal has stored the change. If it cannot, the answer is 503 and the provider should send the request again |
| `GET` with `filter` | Comparisons with `eq`, joined with `and`, such as `userName eq "ada@example.com"` |
| `GET` with `startIndex`, `count`, `attributes` and `excludedAttributes` | Pages of 100 resources, or up to 1,000 with `count` |
| `/ServiceProviderConfig`, `/ResourceTypes` and `/Schemas` | Supported |
| `/Bulk`, `/Me`, sorting, ETags, and `/.search` without a resource type | Not supported |

Attributes that the portal does not keep are ignored. `Remove` on `members` with a list of values removes only those members, as Entra ID means it. The standard would remove everyone.

### Through release 0.20

The connector updates a user or group only from a complete object sent with PUT. It answers PATCH (SCIM PatchOp) with 501 Not Implemented, so configure your provider to send full replacements. It has no list, filter or discovery endpoints: `GET /scim/v2/Users?filter=…` and `GET /scim/v2/ServiceProviderConfig` return 405. Check that your provider can create users and groups without looking them up first.

The connector keeps resource IDs in memory. After restarting it, replay users before groups to restore that lookup state. Until then, a delete returns 404 and the user or group stays in the portal.

A rename in that time leaves the old record too. Before release 0.20, a rename always leaves the old group with its members, so delete the group and create it again instead.

[Provisioning script](https://github.com/seikika/seikika/blob/main/examples/reference-portal/tools/scim_feed.py) · [Connector acceptance test](https://github.com/seikika/seikika/blob/main/scripts/m4-acceptance.sh)

## Troubleshoot provisioning

- If the provider gets `401`, check the bearer token it sends against `SEIKIKA_SCIM_TOKEN`.
- If the provider gets `502`, or `503` from release 0.21, check the connector's reachability to the portal, its connector name, and the ingest token on both processes.
- If a group arrives without members, check that its member IDs refer to users the connector has received. Through release 0.20, they must have arrived since its last start.

[Connector implementation](https://github.com/seikika/seikika/tree/main/crates/seikika-connector-scim/src) · [Portal manifest](/operators/manifest/)
