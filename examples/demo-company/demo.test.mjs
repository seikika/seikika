import assert from 'node:assert/strict';
import { test } from 'node:test';
import { wake } from './hosting/wake.mjs';
import { answer } from './stand-in.mjs';
import { visit } from './visitor.mjs';

const seen = [];
const portal = async (request) => {
  seen.push(request);
  return new Response('<html><head></head><body class="x"><div id="root"></div></body></html>', { headers: { 'content-type': 'text/html', etag: 'a' } });
};
const ask = (path, init) => visit(new Request(`http://demo${path}`, init), { portal, token: 'secret' });

test('a visitor reads as Ada, whoever they say they are', async () => {
  const response = await ask('/', { headers: { authorization: 'Bearer mine', 'x-seikika-user': 'grace', cookie: 'a=b', accept: 'text/html' } });
  const sent = seen.pop().headers;
  assert.equal(sent.get('authorization'), 'Bearer secret');
  assert.deepEqual([sent.get('x-seikika-user'), sent.get('cookie'), sent.get('accept')], [null, null, 'text/html']);
  const page = await response.text();
  assert.match(page, /<body class="x"><aside class="demo-bar"/);
  assert.equal(response.headers.get('etag'), null);
  assert.doesNotMatch(page, /secret/);
});

test('a visitor can read a page, preview a request, and write nothing', async () => {
  assert.equal((await ask('/v1/graphql', { method: 'POST', body: '{}' })).status, 200);
  assert.equal((await ask('/v1/actions/create-service/previews', { method: 'POST', body: '{}' })).status, 200);
  seen.length = 0;
  for (const [method, path] of [['POST', '/v1/actions/create-service/runs'], ['POST', '/v1/announcements'],
    ['POST', '/v1/ingest'], ['PUT', '/v1/entities/a/native/b'], ['DELETE', '/v1/announcements/1'], ['POST', '/mcp'],
    ['POST', '/v1/actions/a/previews/../runs'], ['GET', '/metrics'], ['GET', '/v1/ops/derived'], ['GET', '/v1/connectors']]) {
    assert.equal((await ask(path, { method })).status, 403, `${method} ${path}`);
  }
  assert.equal(seen.length, 0);
  const { detail } = await (await ask('/v1/actions/create-service/runs', { method: 'POST' })).json();
  assert.match(detail, /The demo stops here/);
});

test('links to made-up tools lead to a page that says so, and nowhere else', async () => {
  const page = await ask(`/outside?to=${encodeURIComponent('https://github.acme.example/<script>')}`);
  assert.match(await page.text(), /&#60;script&#62;/);
  assert.equal((await ask('/outside?to=https://example.com/')).status, 404);
  assert.equal((await ask('/outside?to=https://github.acme.example.evil.test/')).status, 404);
});

test('the stand-in answers reads and refuses writes', async () => {
  const given = { files: [], repositories: ['pricing'], now: Date.UTC(2026, 11, 29) };
  const get = async (path) => (await answer(new Request(`http://tools${path}`), given)).json();
  const { workflow_runs: runs } = await get('/github/repos/acme/pricing/actions/runs?branch=main');
  assert.equal(runs[0].conclusion, 'failure');
  assert.ok(runs.every((run) => run.head_branch === 'main'));
  assert.deepEqual(await get('/github/repos/acme/nothing/pulls'), { message: 'Not Found' });
  const { oncalls } = await get('/pagerduty/oncalls?escalation_policy_ids%5B%5D=CHECK');
  assert.equal(oncalls[0].user.summary, 'Priya Raman');
  assert.equal(oncalls[0].end, '2027-01-04T08:00:00.000Z');
  assert.equal((await answer(new Request('http://tools/github/orgs/acme/repos', { method: 'POST' }), given)).status, 403);
});

test('the hosted demo waits for the portal, but not for ever', async () => {
  const replies = [() => { throw new Error('not listening'); }, () => new Response('', { status: 503 }), () => new Response('ok')];
  assert.equal(await wake(async () => replies.shift()(), { pause: 1 }), true);
  assert.equal(replies.length, 0);
  assert.equal(await wake(async () => new Response('', { status: 503 }), { patience: 20, pause: 1 }), false);
});
