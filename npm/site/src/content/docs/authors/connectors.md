---
title: Write a connector
description: Choose a connector language, build the Rust scaffold, and inspect the records your program sends.
sidebar:
  order: 2
---

A connector is a program that collects data and sends records to Seikika. Choose your starting point.

- **Python, TypeScript / Node, Go, or another language.** Write a small executable and read its first catalog entity with the released CLI. The guide includes a raw stdio example in Perl. [Build your first stdio connector](/authors/connector-quickstart/)
- **Rust.** Follow the scaffold below to emit one record and test it with the CLI. The Rust SDK also supports remote HTTP connectors. [SDK reference](/reference/sdks/)

## Build the scaffold

You need the [Seikika source checkout and CLI](/start/install/#build-from-source) and Rust. From the checkout root, run:

```bash
cd examples/connector-scaffold
cargo build
```

The scaffold pins its Rust toolchain and uses the SDK from the checkout. The build produces `target/debug/example-connector`.

## Test the protocol

From the scaffold directory, run:

```bash
seikika connector test --name example --portal portal -- target/debug/example-connector
```

Seikika reads the named connector's configuration from `portal/seikika.yaml`. Look for passing checks for startup, capabilities, and resync. A resync asks the connector to send its current records.

## Inspect a record

```bash
seikika connector drive --kinds example-item --format catalog \
  --config '{"seed":"alpha"}' -- target/debug/example-connector
```

The driver starts the connector and requests records for `example-item`. Look for an output line with `"kind":"example-item"` and `"id":"example:alpha"`. The default `records` format shows protocol fields such as `externalId`.

## Adapt the connector

1. Update the scaffold's SDK path if you move it outside this repository. Choose a published version and open its API reference. [SDK reference](/reference/sdks/), [Release notes](/start/versions/)
2. Implement the SDK's `Source` trait with a name, the version from `CARGO_PKG_VERSION`, capabilities, and a handler. Start it with `run_stdio`.
3. Read connector configuration from the `SEIKIKA_CONNECTOR_CONFIG` JSON. Use [logical secret names](/authors/secrets/) for credentials.
4. Update the example manifest's `records` and mappings. Run both commands again and check that the expected kind, ID, and fields arrive.

For the language-neutral exchange, see the [stdio protocol reference](/reference/connector-protocol/). For remote connectors, see the [connector control design](https://github.com/seikika/seikika/blob/main/docs/design/connector-control.md) and its [JSON Schema](https://github.com/seikika/seikika/blob/main/crates/seikika-model/schema/connector-messages.schema.json). For examples of how operators configure shipped connectors, see the [connector directory](/connectors/).

## Run it from your portal

In the manifest, set the connector's `package` to the path of your program, such as `./connectors/teams.py`. A relative path starts at the directory of `seikika.yaml`. `seikika validate` does not check that the program exists.

A running portal does not pass its environment to a connector, except `PATH`, `HOME`, `TMPDIR` and the proxy and certificate variables. Pass every setting through `config`, with `${secret:NAME}` for a credential.

## Replace a Backstage entity provider

A connector does the work of an entity provider. A completed scan replaces everything that the connector sent before, like a `full` mutation. The portal asks for scans on the `freshness` interval in the manifest, so you need no scheduler. Send your system's own fields and map them to a kind in the manifest. You do not build `Component` envelopes.

**Import teams as `Group` and people as `User`.** Seikika defines both kinds, so leave out `fields` and `relations`. The home page, ownership and permissions use them, and a kind that you name `Team` yourself gets none of that:

```yaml
kinds:
  - name: Group
    identityFrom: [connector:directory]
    sources: {default: [connector:directory]}
    map:
      - from: directory/team
        id: "'group:' + record.slug"
        set: "{'title': record.name, 'members': record.logins}"
```

The entity's ID comes from `id` in the `map`, not from the external ID. If it contains a name that changes, a rename makes a new entity, and links to the old one stop working. Two records with the same `id` become one entity without a message.

A scan that would remove 90% or more of a kind's records is held, and the portal keeps them. A kind with a single record is not protected. If the removal is right, send a [`delete` message](/reference/connector-protocol/#targeted-reads-and-failures) for each record. The Python, Node and Go SDKs have no call for it, so write that connector on the protocol directly.

## Replace a Backstage processor

| Your processor | In Seikika |
|---|---|
| Adds or renames fields | The `set` expression in the kind's `map`. [It can test and join text, but not change it](/operators/manifest/#relate-entities) |
| Adds fields to a kind that a package defines | `kindExtensions`, with your own namespace |
| Emits relations | [`relations` in the kind's `map`](/operators/manifest/#relate-entities) |
| Validates an entity | A scorecard rule. It reports the problem and does not reject the entity |
| Looks something up in another system | A connector that sends those records, with [its own `map` rule and an entry in `sources`](/operators/manifest/#fill-one-kind-from-two-connectors) |
| Reads a custom kind from `catalog-info.yaml` | Keep Backstage's catalog backend, and list the kind in the [Backstage connector's `kinds`](/connectors/backstage/reference/#settings) |

## Publish a first-party guide

List at least two distinct decisions your connector supports. For each, identify the reader, the field or relationship they inspect, and what they can do with it. Put one reproducible fixture under **Worked example** after the use cases. If both uses lead to the same action, revisit the connector’s capabilities before publishing. The first-party publishing standard includes the review criteria, shared components and screenshot workflow. [Connector publication standard](https://github.com/seikika/seikika/blob/main/docs/design/connector-field-guides.md) · [GitLab worked example](/connectors/gitlab/example/)
