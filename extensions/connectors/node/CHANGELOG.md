# @seikika/connector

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
