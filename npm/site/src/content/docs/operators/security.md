---
title: Review Seikika's security
description: Check what a portal trusts, records, connects to and stores before you approve it.
---

Use this page to answer the questions of a security review. It links to the procedures for each topic.

## Who and what you trust

| Party | Trust |
| --- | --- |
| People who can merge to the portal's configuration, or change its environment | Full. A manifest can start programs and run commands as the server's user, so protect that repository as you protect production |
| Connectors | High. Each is a separate process with only its own credentials. It can read files that the server's user can read, and it can use the network |
| [Your own pages and components](/authors/portal-components/), also those that a package brings | Full. They run in the browser of signed-in readers, administrators included, and can do what that reader can |
| Child portals | For their own data only. [Federation threat model](https://github.com/seikika/seikika/blob/main/docs/design/federation-threat-model.md) |
| Signed-in people and agents | What the [authorization model](/operators/access/) allows |

On Linux with Landlock, a connector cannot read the memory or environment of another. Set `SEIKIKA_CONNECTOR_CONFINEMENT=required`, because the default starts connectors without that protection where the host does not offer it.

To limit a connector's files and network, run it on another host with `runtime: remote`, or use your platform's network policy. [Connector secrets and isolation](/operators/secrets/)

## What is recorded about who did what

**Release 0.22 and older have no audit log.** In the Next edition, the portal keeps [an audit log](https://seikika.com/next/operators/audit-log/) of sign-ins, changes, approvals, access tokens and refusals, with the person, the time and the result. It has two limits. Whoever can write to the database can change it, so copy it to a system that they cannot change. An entry made with `seikika token` names the database role and the computer account that ran it, and does not verify the person.

Every release has these records:

| Event | Record |
| --- | --- |
| Someone requests, approves, rejects or cancels an action | The run in Postgres, with the requester, the approvers, the inputs, the effects and each state |
| Someone changes a value in the portal | The value's history in Postgres, with the author, the reason and the time |
| Someone creates an access token | A row in Postgres with the person it is for and the time. It does not say who created it, so restrict access to the database |
| Someone reads pod logs in the portal | A line in the portal's log with the person, the entity and the pod |
| Any other request | A line in the portal's log with the method, the route and the status. It does not name the person |
| A sign-in fails | A warning in the portal's log with the reason |

The portal does not record who read an entity. If you must keep evidence of access, record it in your access proxy, and send both logs to a store that the portal cannot change. Changes to the configuration and permission model have their history in Git.

## What it connects to

Seikika does not send usage data to its maintainers. A running portal connects to these places, and only when you configure them:

| Destination | When |
| --- | --- |
| Postgres | Always, in a shared portal |
| Your identity provider | Sign-in and token checks |
| Your secret manager | When the portal starts and resolves connector configuration |
| The systems your connectors, actions and child portals use | Reads and actions |
| Your OpenTelemetry Collector | When `OTEL_EXPORTER_OTLP_ENDPOINT` is set |
| Your mail server and webhooks | Notifications, if you configure them |

OpenFGA runs beside the server and listens on loopback only. `seikika install` downloads packages, connectors and OpenFGA from GitHub or your registry, so run it when you build your image.

## How data is protected

| Topic | What Seikika does | What you do |
| --- | --- | --- |
| HTTPS | The server speaks HTTP | End TLS at your proxy |
| Postgres | A remote connection checks the server's certificate and name unless you set `sslmode` | Provide the certificate authority |
| Data at rest | It stores access tokens and sessions as hashes. It encrypts nothing else | Encrypt the database volume and its backups |
| Browser | Portal pages load scripts, styles and data from the portal only, and cannot be framed. This does not contain a page of your own that you do not trust | |
| Metrics | `/metrics` answers without sign-in, with the names of your connectors | Block that path at your proxy |
| Request limits | It limits expensive filters for each caller. It has no general request limit | Set request limits at your proxy |

## Personal data

The portal stores the personal data that your connectors send, such as names, logins and email addresses. It also stores who holds a token, who requested or approved an action, and who changed a value.

Seikika has no command that erases one person. To remove someone:

1. Delete them in the source. The next complete read removes them from the current catalog.
2. [Revoke their tokens and end their sessions](/operators/access/).
3. Decide what to do with run records and the history of values they changed. Seikika keeps both with the person's name, without a time limit.

Backups, exported reports and logs keep their own copies.

## Verify a release

Each release archive has a SHA-256 file. Archives and the container image also have signed build provenance.

```sh
sha256sum -c seikika-cli-x86_64-unknown-linux-gnu.tar.xz.sha256
gh attestation verify seikika-cli-x86_64-unknown-linux-gnu.tar.xz --repo seikika/seikika
```

Pin the image by digest. Releases have no software bill of materials, so scan the image yourself.

## Updates and vulnerability reports

Security fixes go into the latest release. Older releases do not get them, so plan to upgrade.

Report a vulnerability through [GitHub private reporting](https://github.com/seikika/seikika/security/advisories/new), not in a public issue. We acknowledge a report within three business days, aim to confirm it within 14 days, and target a fix within 90 days of confirmation. [Security policy](https://github.com/seikika/seikika/security/policy)
