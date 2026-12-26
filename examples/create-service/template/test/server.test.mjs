import assert from 'node:assert/strict';
import { after, before, test } from 'node:test';
import { server } from '../src/server.mjs';

let origin;
before(async () => {
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  origin = `http://127.0.0.1:${server.address().port}`;
});
after(() => server.close());

test('the health check answers ok, and other paths are not found', async () => {
  const health = await fetch(`${origin}/healthz`);
  assert.equal(health.status, 200);
  assert.equal(await health.text(), 'ok');
  assert.equal((await fetch(`${origin}/missing`)).status, 404);
});
