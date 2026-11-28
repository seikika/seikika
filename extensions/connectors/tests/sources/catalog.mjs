import { serve } from '../../node/index.mjs';

function* broken() {
  yield ['item:first', { title: 'first' }];
  throw new Error('private diagnostic');
}

await serve({ name: 'catalog', version: '0.1.0', kinds: {
  empty: { scan: () => [] }, broken: { scan: broken },
} });
