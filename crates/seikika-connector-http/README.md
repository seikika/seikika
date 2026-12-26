# seikika-connector-http

[Show what another tool knows about a component](https://seikika.com/connectors/http/).

A tool in the box that reads any JSON REST API from settings, so a tool needs no program of its own. It only sends `GET` requests. The portal passes `tool`, `url`, `auth`, `headers`, `ca` and `kinds` in `SEIKIKA_CONNECTOR_CONFIG`.

- Each entry in `kinds` is a record kind that you name, with the request that reads it and Common Expression Language (CEL) expressions that pick its fields.
- A kind with `key` is read when someone looks at it, about that key only. The answer goes to the reader and is never stored.
- A kind without `key` is read in full and stored, like the records of any other connector. A list that is longer than its `limit`, or has a page that fails, removes nothing.
- A key must match the pattern in `key`. It is percent-encoded, and a `.` or `..` segment is refused, so a key cannot lead a request to another part of the API.
- Requests go to `url` only, and a redirect is refused. An error names the tool and the status. It holds neither a credential nor the tool's answer.

The packages in [`packages/tools`](../../packages/tools/README.md) are settings for this connector. Read one before you write your own.

Run `scripts/tool-panels-acceptance.sh` for the conformance kit and a served portal over a stand-in of each tool. [Where the stand-in's answers come from](tests/fixtures/README.md) · [Example portal](../../examples/tool-panels/README.md)

[Operator guide](https://seikika.com/connectors/http/) · [Design](../../docs/design/tool-panels.md)
