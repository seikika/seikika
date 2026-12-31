# @seikika/connector

## 0.3.0

### Minor Changes

- A connector can report that its source deleted an item. Yield `DELETED` (Python) or `deleted` (JavaScript) instead of the item's data, or return it from the lookup, and the portal removes the record at once. The Go library has `connector.Deleted`.
  
  A command whose deadline has passed now ends as `cancelled` with the code `deadline_exceeded`, as the protocol says, instead of `failed` with `deadline`. The portal then shows it as timed out.

### Patch Changes

- When a source callback throws an unexpected error, the connector's log now names the error and the lines that threw it. It leaves out the message, which can hold a token or private data. Throw a `ConnectorError` to tell operators why.

## 0.2.2

### Patch Changes

- The task-runner package adds an optional inventory for named checks and scorecards for gradual TypeScript, ESLint and Clippy adoption.
  
  The Node connector now references its published retry options type in JavaScript.

## 0.2.1

### Patch Changes

- Follow the guide links from package listings, actions, plugins and the server image to find setup instructions. Each guide links back to the corresponding distribution or source.

## 0.2.0

### Minor Changes

- Install the stdio connector SDK from npm or PyPI to write and test a record source. Generate a reader and portal manifest with `python -m seikika_connector init DIR` or `npm exec -- seikika-connector-init DIR`. Existing scan and lookup callbacks continue to work. Readers can load host configuration and request a retry after a transient upstream failure. Both distributions ship type information and validate record data before sending it to the host.
