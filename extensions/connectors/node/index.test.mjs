import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { copyFile, mkdir, mkdtemp, readFile, readdir, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { ConnectorError, readConfig } from '@seikika/connector';

function exchange(source, frames) {
  const program = `import { serve, ConnectorError } from '@seikika/connector';\n${source}`;
  const result = spawnSync(process.execPath, ['--input-type=module', '--eval', program], {
    cwd: import.meta.dirname,
    env: { ...process.env, SEIKIKA_CONNECTOR_PROTOCOL: 'v1' },
    encoding: 'utf8',
    input: frames.map(frame => JSON.stringify(frame) + '\n').join(''),
    timeout: 10000,
  });
  assert.ifError(result.error);
  return { ...result, messages: result.stdout.trim().split('\n').filter(Boolean).map(JSON.parse) };
}

function resync(id, kinds = ['item']) {
  return { type: 'command', command: 'resync', command_id: id, kinds };
}

test('invalid source definitions reject before registration', () => {
  const result = exchange(`
    import assert from 'node:assert/strict';
    const valid = { name: 'test', version: '1', kinds: { item: { scan() {} } } };
    for (const invalid of [{ name: '' }, { version: null }, { kinds: {} }, { kinds: ['item'] },
        { kinds: { Item: { scan() {} } } }, { kinds: { item: { scan: false } } },
        { kinds: { item: { scan() {}, lookup: 'yes' } } }]) {
      await assert.rejects(serve({ ...valid, ...invalid }));
    }
  `, []);
  assert.equal(result.status, 0, result.stderr);
  assert.deepEqual(result.messages, []);
});

test('readConfig parses an object and keeps private inputs out of diagnostics', t => {
  const before = process.env.SEIKIKA_CONNECTOR_CONFIG;
  t.after(() => {
    if (before === undefined) delete process.env.SEIKIKA_CONNECTOR_CONFIG;
    else process.env.SEIKIKA_CONNECTOR_CONFIG = before;
  });
  delete process.env.SEIKIKA_CONNECTOR_CONFIG;
  assert.deepEqual(readConfig(), {});
  process.env.SEIKIKA_CONNECTOR_CONFIG = '{"url":"https://example.com","flags":[1,true]}';
  assert.deepEqual(readConfig(), { url: 'https://example.com', flags: [1, true] });
  for (const value of ['', '[1]', 'null', '"private"', '{"private":', '{"n":1e999}']) {
    process.env.SEIKIKA_CONNECTOR_CONFIG = value;
    assert.throws(readConfig, error => error instanceof ConnectorError &&
      error.code === 'configuration' && !error.message.includes('private'));
  }
});

test('validate retry delays before sending diagnostics', () => {
  for (const retryAfter of [-1, NaN, 0.1, null, true, '5', 86401]) {
    assert.throws(() => new ConnectorError('upstream', 'try later', { retryAfter }), RangeError);
  }
  for (const retryAfter of [0, 86400]) {
    assert.equal(new ConnectorError('upstream', 'try later', { retryAfter }).retryAfter, retryAfter);
  }
  assert.throws(() => new ConnectorError('upstream', 5), TypeError);
});

test('add retry hints only after a matching welcome advertises retry', () => {
  const source = `await serve({ name: 'inventory', version: '1', kinds: { item: {
    *scan() { throw new ConnectorError('upstream', 'try later', { retryAfter: 0 }); }
  } } });`;
  for (const [welcome, retry] of [
    [[], false],
    [[{ type: 'welcome', protocol: 'v1', features: ['unrecognized'] }], false],
    [[{ type: 'welcome', protocol: 'v2', features: ['retry'] }], false],
    [[{ type: 'welcome', protocol: 'v1', features: 'retry' }], false],
    [[{ type: 'welcome', protocol: 'v1', features: ['unknown', 'retry'] }], true],
  ]) {
    const result = exchange(source, [...welcome, resync('cmd_test')]);
    assert.equal(result.status, 0, result.stderr);
    assert.deepEqual(result.messages.map(m => m.type), ['register', 'ack', 'complete']);
    const expected = { code: 'upstream', message: 'try later' };
    if (retry) Object.assign(expected, { retryable: true, retry_after: 0 });
    assert.deepEqual(result.messages.at(-1).errors, [expected]);
  }
});

test('invalid data fails the current scan and preserves earlier records and the next command', () => {
  const source = `
    const cycle = {};
    cycle.self = cycle;
    const values = [{ x: undefined }, { x: NaN }, { x: BigInt(1) }, { x: new Date() },
      { x: Symbol() }, { x: [() => 1] }, { x: Array(1) }, { x: '\\ud800' }, { ['\\udc00']: true }, cycle];
    await serve({ name: 'inventory', version: '1', kinds: {
      item: { async *scan() {
        yield ['service:雪', { nested: [{ ok: true }, null] }];
        if (values.length) yield ['service:invalid', values.shift()];
      } },
    } });
  `;
  const requests = Array.from({ length: 11 }, (_, n) => resync('cmd_' + n));
  const result = exchange(source, requests);
  assert.equal(result.status, 0, result.stderr);
  for (const request of requests) {
    const events = result.messages.filter(message => message.command_id === request.command_id);
    if (request === requests.at(-1)) {
      assert.deepEqual(events.map(m => m.type), ['ack', 'record', 'snapshot_complete', 'complete']);
      assert.equal(events.at(-1).status, 'succeeded');
    } else {
      assert.deepEqual(events.map(m => m.type), ['ack', 'record', 'complete']);
      assert.deepEqual(events.at(-1).errors, [{ code: 'source', message: 'source failed' }]);
    }
    assert.deepEqual(events.at(-1).counts, { records: 1, not_found: 0 });
  }
});

test('record nesting counts arrays and accepts the host boundary after a rejected scan', () => {
  const result = exchange(`
    let nested = 'leaf';
    for (let i = 0; i < 125; i++) nested = [nested];
    const payloads = [{ v: [nested] }, { v: nested }];
    await serve({ name: 'test', version: '1', kinds: { item: {
      scan: () => [['item:1', payloads.shift()]],
    } } });
  `, [resync('cmd_1'), resync('cmd_2')]);
  assert.equal(result.status, 0, result.stderr);
  assert.deepEqual(result.messages.map(m => m.type),
    ['register', 'ack', 'complete', 'ack', 'record', 'snapshot_complete', 'complete']);
  assert.equal(result.messages[2].status, 'failed');
  assert.equal(result.messages[2].errors[0].code, 'limit');
  assert.equal(result.messages.at(-1).status, 'succeeded');
});

test('an oversized public error can still complete and serve the next scan', () => {
  const result = exchange(`
    let attempts = 0;
    await serve({ name: 'test', version: '1', kinds: { item: {
      *scan() {
        if (++attempts === 1) throw new ConnectorError('upstream', 'x'.repeat(8 * 1024 * 1024));
      }
    } } });
  `, [resync('cmd_1'), resync('cmd_2')]);
  assert.equal(result.status, 0, result.stderr);
  assert.equal(result.messages[2].errors[0].code, 'limit');
  assert.equal(result.messages.at(-1).status, 'succeeded');
});

test('refresh distinguishes a missing legacy ID from an upstream failure', () => {
  const result = exchange(`
    await serve({ name: 'test', version: '1', kinds: { item: {
      *scan() {},
      async lookup(id) {
        if (id === 'old-id') return null;
        if (id === 'item:one') return { n: 1 };
        throw new Error('private detail');
      }
    } } });
  `, [{ type: 'command', command: 'refresh', command_id: 'cmd_1', kind: 'item', priority: 'interactive',
    deadline: '2099-01-01T00:00:00Z', external_ids: ['old-id', 'old-id', 'item:one', 'item:two'] }]);
  assert.equal(result.status, 0, result.stderr);
  assert.deepEqual(result.messages.map(m => m.type), ['register', 'ack', 'not_found', 'record', 'complete']);
  assert.deepEqual(result.messages.at(-1).counts, { records: 1, not_found: 1 });
  assert.deepEqual(result.messages.at(-1).errors, [{ code: 'source', message: 'source failed' }]);
  assert.doesNotMatch(result.stdout + result.stderr, /private detail/);
  assert.match(result.stderr, /^source failed: Error at \S+:\d+:\d+/m, 'the log names the code that threw');
});

test('starter creates once and rolls back a partial copy', async t => {
  const dir = await mkdtemp(join(tmpdir(), 'connector-init-'));
  t.after(() => rm(dir, { recursive: true, force: true }));
  const entry = join(import.meta.dirname, 'init.mjs');
  const target = join(dir, 'new connector');
  const invoke = (script, ...args) => spawnSync(process.execPath, [script, ...args], { encoding: 'utf8' });
  assert.equal(invoke(entry, '--help').status, 0);
  assert.equal(invoke(entry).status, 2);
  const result = invoke(entry, target);
  assert.equal(result.status, 0, result.stderr);
  assert.deepEqual((await readdir(target)).sort(), ['connector.mjs', 'seikika.yaml']);
  const reader = await readFile(join(target, 'connector.mjs'), 'utf8');
  assert.match(reader, /from '@seikika\/connector'/);
  assert.equal(invoke(entry, target).status, 1);
  assert.equal(await readFile(join(target, 'connector.mjs'), 'utf8'), reader);

  // Simulate a damaged installation missing the second template.
  await copyFile(entry, join(dir, 'init.mjs'));
  await mkdir(join(dir, 'starter'));
  await copyFile(join(target, 'connector.mjs'), join(dir, 'starter/connector.mjs'));
  const incomplete = invoke(join(dir, 'init.mjs'), join(dir, 'partial'));
  assert.equal(incomplete.status, 1);
  assert.ok(!(await readdir(dir)).includes('partial'));
});
