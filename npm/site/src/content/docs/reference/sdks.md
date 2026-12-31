---
title: SDK reference
description: Look up the Python, JavaScript, TypeScript, Go, and Rust connector APIs, package names, and callback behavior.
---

If you are collecting records, start with the connector runtime your team already deploys. If you are presenting records that Seikika has already collected, look up the [UI or report package](#rust-and-ui-packages).

## Connector SDKs

The Python, JavaScript, and Go SDKs implement the v1 stdio contract for pull connectors. The portal starts your executable, then requests a scan or a lookup. The SDK registers your readers, sends their records, and reports the outcome. You supply the connector's name and version, the record kinds your portal declares, and a reader for each kind. The release links below match the [first connector walkthrough](/authors/connector-quickstart/).

| Runtime | Entry point and lookup result | Source reference |
| --- | --- | --- |
| Python 3.10+ | `seikika_connector.serve` accepts a dictionary of `RecordKind` readers. Return `None` for a missing ID. | [Python module and install options](https://github.com/seikika/seikika/tree/v0.21.0/extensions/connectors/python) |
| Node.js 22+ (ES modules) | `serve(source)` accepts iterable or async iterable scans. Return `null` for a missing ID. The TypeScript walkthrough uses Node 22.18+. | [Public types and signatures](https://github.com/seikika/seikika/blob/v0.21.0/extensions/connectors/node/index.d.mts) |
| Go 1.21+ | `connector.Serve` accepts a `Source`. Pass the callback's context to upstream requests. Return `nil, nil` for a missing ID. | [Go module and consumer example](https://github.com/seikika/seikika/tree/v0.21.0/extensions/connectors/go) |

The SDK version controls the library in your executable. The `version` you pass to `serve` identifies the connector you distribute. When upgrading a copied SDK, install the dependency in the environment the portal will launch and test there. [Install a release from PyPI or npm](/authors/connector-quickstart/#switch-to-a-registry-release)

### Python and JavaScript callbacks

| Operation | What the caller supplies | What the portal observes |
| --- | --- | --- |
| Full scan | Python yields `(external_id, dict)` pairs. JavaScript yields `[externalId, data]` pairs from a sync or async iterable. | A record per pair. A scan that runs to completion closes the kind's snapshot, even if it yielded no records. |
| Lookup | Return a data object for the requested ID. JavaScript can also return a promise. Omit the callback for a scan-only kind. | A record or an explicit miss for each distinct requested ID. Lookup leaves other records alone. |
| Failed read | Raise or throw `ConnectorError(code, message)` with a message safe for portal users. Set timeouts on upstream requests. | The command fails. A partially scanned kind stays open. Records already sent can be visible. |

For the exact interface in an installed Python distribution, run `python -m pydoc seikika_connector` in its virtual environment. For JavaScript and TypeScript, open the declaration for the imported `serve` function in your editor. The package README for each published version includes its install commands, supported runtime, and examples. [Python on PyPI](https://pypi.org/project/seikika-connector/) · [JavaScript on npm](https://www.npmjs.com/package/@seikika/connector)

Every external ID needs a prefix of lowercase letters, digits or hyphens, then a colon, such as `inventory:alpha`. The portal rejects other IDs. Keep each ID stable. Keep record data representable as JSON. The command and record sizes, deadline rules, stdout framing and failure messages are specified in the [stdio protocol](/reference/connector-protocol/).

For another runtime, implement the [stdio protocol](/reference/connector-protocol/). For a remote HTTP connector, use the Rust SDK or implement its [remote transport](https://github.com/seikika/seikika/blob/v0.21.0/docs/design/connector-control.md).

## What is versioned

| You build | The version it names | On a mismatch |
|---|---|---|
| A connector | `SEIKIKA_CONNECTOR_PROTOCOL`, `v1` | The connector should exit before it registers |
| A [surface](/operators/surfaces/) | `protocol` in its ready line, `v1` | The server does not use it and logs why |
| A [component for entity pages](/authors/portal-components/) | `apiVersion`, `1` or `2` | The page shows the standard view |

Seikika is before version 1.0 and has published no deprecation period for these. Test your extension against the release you will run.

## Rust and UI packages

Select the matching version on docs.rs or npm when checking a released API.

| Package | Use it to | Reference |
|---|---|---|
| `seikika-connect` | Implement connector reads and serve them over stdio or HTTP. | [Rustdoc on docs.rs](https://docs.rs/seikika-connect/) |
| `@seikika/ui` | Render catalog entities and scorecards with Vue components, theme tokens, and entity helpers. | [Vue package README on npm](https://www.npmjs.com/package/@seikika/ui) |
| `@seikika/astro-report` | Publish a static catalog and scorecard report in Astro. | [Astro report README on npm](https://www.npmjs.com/package/@seikika/astro-report) |

The npm package READMEs describe imports, props, slots, and configuration. Editors can show the comments shipped with the types at the call site. The [npm package directory](/authors/npm/) also links to the source for each package.

For a first connector, follow [Write a connector](/authors/connectors/). For a static report, follow [Generate and host a static report](/operators/publish/). Browse [Storybook](/storybook/) for rendered component examples.
