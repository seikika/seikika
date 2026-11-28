# @seikika/connector

This local ESM package connects a Node or TypeScript source to the Seikika box. Its runtime uses Node's standard library. Install from the checkout using `npm install /path/to/seikika/extensions/connectors/node`.

### `@seikika/connector`

`serve` registers each key in `kinds` for full scans. Supply `lookup` to advertise targeted refresh. Return plain JSON data or `null` for a genuine lookup miss. Throw a `ConnectorError(code, message)` when the caller should see a particular failure. Give each upstream request a timeout.

```js
import { serve } from '@seikika/connector';

const items = new Map([['example:alpha', { id: 'alpha', title: 'Example alpha' }]]);
await serve({
  name: 'example',
  version: '0.1.0',
  kinds: { 'example-item': { scan: () => items.entries(), lookup: id => items.get(id) ?? null } },
});
```

Run the script as the program after `--` in `seikika connector test`. TypeScript declarations ship with the package. [Full author guide and protocol](../README.md)
