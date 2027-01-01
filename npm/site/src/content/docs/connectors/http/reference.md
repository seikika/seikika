---
title: HTTP connector configuration
description: Settings, sign-in, requests, paging and likely failures for the connector that reads any JSON REST API.
sidebar:
  label: Configuration
  order: 2
---

In `seikika.yaml`, find the entry for this connector and put these settings under `config`.

For the common tools, [a package](/operators/tool-panels/) has them ready. [Connector overview](/connectors/http/) · [Worked example](/connectors/http/example/)

## Settings

| Setting | Default or requirement | How to use it |
| --- | --- | --- |
| `tool` | Required | The product’s name in messages, such as `SonarQube`. |
| `url` | Required | Base address of the API. Every request goes to this origin and path, and a redirect is refused. Use `https`: over `http`, anyone on the network between the portal and the tool can read the credential. |
| `auth` | Omitted | [How to sign in](#sign-in). |
| `headers` | Omitted | Headers for every request, such as `Accept`. |
| `ca` | Omitted | A certificate authority to trust as well as the system’s, as PEM. |
| `probe` | Omitted | In the Next edition: a request that the API always answers, such as `{path: /api/health}`. With it, a wrong `url` is reported as one. Without it, a live read cannot tell a wrong `url` from a key that the tool does not know. |
| `kinds` | Required | Record kinds, each with [the request that reads it](#record-kinds). You choose the names. |

## Sign in

Set one of these under `auth`. A secret that is not set stops the connector.

| Setting | What is sent |
| --- | --- |
| `bearer: "${secret:name}"` | `Authorization: Bearer` with the token. Set `scheme` for an API that writes something else before the token, such as `"Token "`. The token follows it directly, so end it with a space when the API needs one. |
| `basic: {user, password}` | HTTP Basic. |
| `headers: {X-Api-Key: "${secret:name}"}` | The headers as you write them. |
| `githubApp: {appId, privateKey, installationId}` | An installation token of a GitHub App, made for each read. |
| `none: true` | Nothing, for an API that needs no sign-in. |

## Declare the connector

This connector asks a deployment tool for one service’s releases when someone looks. The panel shows them.

```yaml
connectors:
  - name: releases
    package: builtin:http
    runtime: in-image
    config:
      tool: Shipyard
      url: https://shipyard.example.com/api
      auth: {bearer: "${secret:shipyard-token}"}
      kinds:
        release:
          key: '[a-z0-9-]+'
          get:
            path: '/services/{{ key }}/releases'
            query: {limit: '10'}
          items: response.releases
          record: >-
            {'version': item.version, 'state': item.state,
            'url': item.html_url, 'at': item.created_at}
    records: [release]

panels:
  - name: releases
    title: Releases
    kinds: [Component]
    from: releases/release
    select: "'example.com/shipyard' in entity.annotations ? entity.annotations['example.com/shipyard'] : null"
    show: >-
      {'title': record.version, 'url': record.url, 'status': record.state,
      'tone': record.state == 'failed' ? 'danger' : 'success', 'at': record.at}
    empty: Not released yet
```

## Record kinds

| Setting | Default or requirement | How to use it |
| --- | --- | --- |
| `key` | Omitted | A pattern that a key must match in full. With it, the kind is read about one key when someone looks, and never stored. Without it, the kind is read in full on its `freshness` interval, and stored. |
| `get.path` | Required | The path after `url`. Empty reads `url` itself. |
| `get.query` | Omitted | Query parameters. A list gives the parameter once for each element, and `null` leaves it out. |
| `get.slash` | `/` | What a `/` in a `{{+ … }}` value becomes, for an API that puts something between folders, such as Jenkins’ `/job/`. |
| `get.unknown` | `[404]` | Statuses that mean the tool has no such thing. |
| `items` | The whole answer | CEL over `response` giving the list of items, or one item. |
| `next` | Omitted | How to get the next page, for a kind without `key`: `link: true` for a `Link` header, `page: {query, first, step}` for a page number, where `first` and `step` default to 1, or `cursor: {query, value}` with CEL over `response`. From release 0.21, a page whose items `items` all leaves out is not taken for the last. A full read fails when the answer names a next page and `next` is not set. |
| `with` | Omitted | More requests for each item, by name. Each has `path` and `query`, which can use `item`, and gives its whole answer as `with.NAME`. With `items`, `next` or `limit` of its own, it gives the list of items on every page. `null` means that the tool has no such thing. |
| `id` | Required without `key` | CEL giving the record’s external ID. |
| `record` | The item | CEL over `item` and `with` giving the record. With `key`, it can also give a list of records. |
| `limit` | 20 with `key`, 10,000 without | The most items to read. |

Expressions can take text apart and put it together with `split`, `join`, `trim`, `replace` and `substring`. For example, `key.split('/')[0]` is what stands before the first slash.

`{{ … }}` in a path or query holds a CEL expression. Its value is percent-encoded and stays inside its part of the address. `{{+ … }}` keeps slashes, for a key such as `acme/payments`. A `.` or `..` segment is refused in both.

## The panel

A `panels` rule puts records on a page. The connector does not need one: a kind that is read in full can also be mapped to entities, as any connector’s records can.

| Setting | How to use it |
| --- | --- |
| `name`, `title`, `kinds` | Its name in the API, its heading, and the kinds of entity it can appear on. |
| `from` | The connector and record kind, such as `releases/release`. |
| `select` | CEL over `entity` and `policy` giving the key, a list of up to ten, or `null` for no panel. |
| `show` | CEL over `record` and `key` giving one line, or `null` to leave it out: `title`, and optionally `url`, `status`, `tone`, `at`, `detail` and `facts` (a list of `[label, value]`). |
| `tone` in `show` | `success`, `accent`, `warning`, `danger` or `neutral`. |
| `link`, `empty` | CEL over `key` giving the page in the tool, and what to say when there is nothing. |
| `facet` | `public`, `owner` or `operator`. The default is `public`: everyone who can view the entity. |
| `team` | With `true`, the page of the group or user that owns the entity shows it too. |
| `key` | For stored records only: CEL over `record` giving the key it belongs to. |

## Limits

A request may take 12 seconds and an answer may have 8 MiB. A full read stops at 1,000 pages. If a list is longer than its `limit` or a page fails, the read fails and the stored records stay as they were.

Only `GET` is sent, so an API that needs `POST`, such as a GraphQL one, cannot be read.

## Check the settings before you deploy

`seikika validate` does not check the expressions inside `config`. This command starts each connector with its settings and names the one that is wrong:

```sh
seikika connector test --all --portal .
```

## Fix a failed read

A stored kind’s error is on the portal’s Operations page. A live kind’s error is in the panel.

| Message | What to do |
| --- | --- |
| `answered HTTP 401` or `403` | The credential is wrong, has expired or lacks a permission. |
| `does not seem to lead to` | `url` is wrong: the tool has nothing at the `probe` address. |
| `it redirects` | Set `url` to the address it leads to. A login page often answers this way. |
| `could not be reached` | Check that the portal can reach `url`. If the tool signs its own certificate, set `ca`. |
| `does not look like a key` | The entity’s annotation does not match the pattern in `key`. |
| `did not answer … with JSON` | A login page or proxy answered. Use the API’s own address. |
| The connector does not start | An expression or a pattern is wrong, or a secret is not set. The portal’s log names the setting. |

[Connector implementation](https://github.com/seikika/seikika/tree/main/crates/seikika-connector-http/src) · [Packages to copy from](https://github.com/seikika/seikika/tree/main/packages/tools) · [Portal manifest](/operators/manifest/)
