import { deleted, serve } from '../../node/index.mjs';

function* broken() {
  yield ['item:first', { title: 'first' }];
  throw new Error('private diagnostic');
}

const changed = new Map([['item:kept', { title: 'kept' }], ['item:gone', deleted]]);

await serve({ name: 'catalog', version: '0.1.0', kinds: {
  empty: { scan: () => [] }, broken: { scan: broken },
  changed: { scan: () => changed, lookup: id => changed.get(id) ?? null },
} });
