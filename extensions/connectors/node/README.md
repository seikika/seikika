# @seikika/connector

[Write a JavaScript connector and test its records](https://seikika.com/authors/connectors/).

Write a Seikika connector that reads an upstream system and serves its records to a portal. This tool runs on Node.js 22 or later, uses ES modules, and has no runtime dependencies. JavaScript and TypeScript share the same entry point.

## Write and run a connector

Install the SDK in your connector project. Before the first npm release, install a tarball built with `npm pack` in this package’s directory.

```sh
npm install @seikika/connector
```

Generate a reader and its portal manifest in a new directory under your project. This uses the SDK you installed in the parent. An existing destination is left intact.

```sh
npm exec -- seikika-connector-init inventory
seikika connector test --name example --portal inventory -- node inventory/connector.mjs
seikika connector drive --kinds example-item -- node inventory/connector.mjs
```

The scan reports `example:alpha` with the title `Example alpha`. Edit `inventory/connector.mjs` to read your upstream system and `inventory/seikika.yaml` to map the returned fields. Run the same two commands after each change.

## Implement the reader in an existing project

Save this as `inventory.mjs`. The scan enumerates every item. The lookup reads one item by its stable, namespaced external ID.

```js
import { serve } from '@seikika/connector';

const items = new Map([['example:alpha', { id: 'alpha', title: 'Example alpha' }]]);
await serve({
  name: 'example',
  version: '0.1.0',
  kinds: {
    'example-item': {
      scan: () => items.entries(),
      lookup: id => items.get(id) ?? null,
    },
  },
});
```

With the Seikika CLI on your path, request a full scan.

```sh
seikika connector drive --kinds example-item --format catalog -- node inventory.mjs
```

The output contains an `example-item` with title `Example alpha`. To check registration, refresh and snapshot handling against your portal, declare `example` and its `example-item` record kind in the manifest and run the conformance command.

```sh
seikika connector test --name example --portal ./portal -- node inventory.mjs
```

[Create the example portal and read the mapped entity](https://seikika.com/authors/connector-quickstart/)

## API reference

### `@seikika/connector`

| Export | Contract |
| --- | --- |
| `serve(source)` | Registers the connector, serves one v1 stdio command at a time and resolves after stdin closes and accepted work completes. Unsupported protocol versions and invalid source definitions fail before registration. Keep stdout for protocol traffic. |
| `Source` | TypeScript interface with a nonempty connector `name`, implementation `version`, and a `kinds` map with at least one reader. Kind names contain lowercase ASCII letters, digits and hyphens. |
| `RecordKind.scan()` | Returns an iterable or async iterable of `[externalId, data]` pairs. Use an async generator to read pages as needed. An empty successful scan completes its snapshot and allows removal of all previously reported records of that kind. Throw if any page fails. |
| `RecordKind.lookup(id)` | Optional synchronous or async lookup. Return a data object for a match or `null` for a confirmed miss. Omitting the callback advertises a scan-only kind. A refresh visits each distinct requested ID once. |
| `deleted` | Yield or return it instead of a data object when the source itself reports that it deleted the item, such as a tombstone in a change feed. The portal then removes the record at once. `null` leaves the record until the next full scan. |
| `Data`, `Json` | TypeScript types for a plain JSON object and a JSON value. Use string keys, well-formed Unicode, finite numbers and dense arrays. Use strings for large integer IDs. Each UTF-8 wire frame can occupy at most 8 MiB before its line ending. |
| `readConfig()` | Parses the JSON object in `SEIKIKA_CONNECTOR_CONFIG` and defaults to `{}` when absent. Invalid input raises a `ConnectorError` with code `configuration`. Validate the fields your reader requires before calling `serve`. |
| `ConnectorError(code, message, options?)` | Reports an intentional failure to the host. Keep both strings safe for portal users. Set `{ retryAfter: seconds }` to request redelivery after 0–86400 whole seconds. Hosts advertising `retry` decide whether to redeliver. Other thrown errors become a generic `source` failure. |

TypeScript users can import `type Data`, `type Json`, `type RecordKind` and `type Source`. Use ESM with NodeNext resolution. The package includes a TypeScript example that bounds each Grafana request, handles HTTP 404, and asks the host to retry HTTP 503. Node 22.18 and later can run TypeScript from your project directory. Copy the installed example there, then replace the URL and UID below with those of a dashboard you can read.

```sh
cp node_modules/@seikika/connector/grafana-dashboards.mts ./grafana-dashboards.mts
seikika connector drive --kinds dashboard \
  --config '{"url":"http://127.0.0.1:3000","uid":"seikika-runtime"}' \
  -- node grafana-dashboards.mts
```

## Operating the reader

- Bound each upstream call, for example with `fetch(url, { signal: AbortSignal.timeout(5000) })`. The SDK checks the command deadline between callbacks. A pending callback holds the serial reader, including incoming cancels. The supervisor can restart an overdue process.
- Make reads safe to repeat. A failed command can already have emitted records and completed earlier kinds. The failing kind emits no snapshot marker. Return a missing result only after your upstream confirms absence.
- Send diagnostics to stderr and keep tokens, request headers and private upstream response bodies out of them. Use a short public failure message such as `throw new ConnectorError('upstream', 'Inventory returned HTTP 503', { retryAfter: 5 })`.
- An error that is not a `ConnectorError` reaches the portal as `source failed`. The SDK writes its name and the lines that threw it to stderr, without its message, which can hold a secret.
- For a register-only session, check the host supplied a valid command and correlation ID. For a failed scan, inspect the completion code, check the reader’s record IDs and data, and reproduce against the same configuration with `connector drive`.

The SDK handles full scans and external-ID refresh over stdio. The wire major, the SDK package version and your connector implementation version are independent. A host without feature negotiation receives baseline v1 replies. See the wire reference for other scopes, actions and remote HTTP transport. [Protocol](https://seikika.com/reference/connector-protocol/) · [Integration fixtures and host checks](https://github.com/seikika/seikika/tree/main/extensions/connectors/tests)
