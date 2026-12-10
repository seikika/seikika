import { serve } from '@seikika/connector';

const items = new Map([
  ['example:alpha', { id: 'alpha', title: 'Example alpha' }],
]);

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
