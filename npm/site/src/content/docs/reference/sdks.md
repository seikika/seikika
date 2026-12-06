---
title: SDK reference
description: Find connector SDKs for Python, TypeScript, Go, and Rust, plus the Vue and Astro package references.
---

If you are collecting records, start with the connector runtime your team already deploys. If you are presenting records that Seikika has already collected, look up the [UI or report package](#rust-and-ui-packages).

## Connector SDKs

The Python, TypeScript, and Go SDKs below use the same v1 stdio contract. Each reader supplies a full scan and can add a lookup by external ID. The examples use source revision `b7c955d` with the v0.2.1 CLI. Install the SDK from that checkout or copy its runtime files with their license. [First connector walkthrough](/authors/connector-quickstart/)

| Runtime | Entry point and lookup result | Source reference |
| --- | --- | --- |
| Python 3.10+ | `seikika_connector.serve` accepts a dictionary of `RecordKind` readers. Return `None` for a missing ID. | [Python module and install options](https://github.com/seikika/seikika/tree/b7c955db7f360bb629b1d5a7b8ed1c33260a8907/extensions/connectors/python) |
| Node.js 22+ (ES modules) | `serve(source)` accepts iterable or async iterable scans. Return `null` for a missing ID. The TypeScript walkthrough uses Node 22.18+. | [Public types and signatures](https://github.com/seikika/seikika/blob/b7c955db7f360bb629b1d5a7b8ed1c33260a8907/extensions/connectors/node/index.d.mts) |
| Go 1.21+ | `connector.Serve` accepts a `Source`. Pass the callback's context to upstream requests. Return `nil, nil` for a missing ID. | [Go module and consumer example](https://github.com/seikika/seikika/tree/b7c955db7f360bb629b1d5a7b8ed1c33260a8907/extensions/connectors/go) |

For another runtime, implement the [stdio protocol](/reference/connector-protocol/). For a remote HTTP connector, use the Rust SDK or implement its [remote transport](https://github.com/seikika/seikika/blob/b7c955db7f360bb629b1d5a7b8ed1c33260a8907/docs/design/connector-control.md).

## Rust and UI packages

Select the matching version on docs.rs or npm when checking a released API.

| Package | Use it to | Reference |
|---|---|---|
| `seikika-connect` | Implement connector reads and serve them over stdio or HTTP. | [Rustdoc on docs.rs](https://docs.rs/seikika-connect/) |
| `@seikika/ui` | Render catalog entities and scorecards with Vue components, theme tokens, and entity helpers. | [Vue package README on npm](https://www.npmjs.com/package/@seikika/ui) |
| `@seikika/astro-report` | Publish a static catalog and scorecard report in Astro. | [Astro report README on npm](https://www.npmjs.com/package/@seikika/astro-report) |

The npm package READMEs describe imports, props, slots, and configuration. Editors can show the comments shipped with the types at the call site. The [npm package directory](/authors/npm/) also links to the source for each package.

For a first connector, follow [Write a connector](/authors/connectors/). For a static report, follow [Generate and host a static report](/operators/publish/). Browse [Storybook](/storybook/) for rendered component examples.
