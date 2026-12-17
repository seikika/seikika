// Each executable is a separate release boundary. Preserve the archived
// source and sample so later CI builds the same old reader from scratch.
import assert from 'node:assert/strict'
import { execFileSync, spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { mkdtempDisposableSync, readFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'

const cwd = join(import.meta.dirname, 'compatibility')
const read = name => readFileSync(join(cwd, name))
const sample = read('v1.json')
const value = JSON.parse(sample)
const encode = patch => JSON.stringify({ ...value, ...patch })
const digest = bytes => createHash('sha256').update(bytes).digest('hex')

function matrix(old, future) {
  let count = 0
  function expect(input, before = 'ok', after = before) {
    for (const [reader, expected] of [[old, before], [future, after]]) {
      const got = execFileSync(reader[0], reader.slice(1), { cwd, input, timeout: 10000 })
      assert.equal(got.toString(), expected + '\n', reader[0] + ' case ' + count)
    }
    count++
  }
  expect(sample)
  for (const scheme of ['git', 'tree', 'sql', 'window', 'publication', 'image']) {
    expect(encode({ state: { scheme, value: 'tenant-a:state-5' } }))
  }
  expect(encode({ format: 'seikika.observations/2' }), 'unsupported')
  expect(encode({ state: { scheme: 'stream', value: 'offset-1' } }), 'unsupported', 'ok')
  expect(encode({ requires: ['complete'], extensions: { complete: true } }), 'unsupported')
  for (const patch of [
    { format: null }, { format: '' }, { id: '' }, { portal: 'bad/name' }, { scope: 'a'.repeat(129) },
    { observed: true }, { observed: 1 }, { task: 'A'.repeat(64) }, { artifact: 'x' }, { extra: 1 },
    { state: { scheme: 'tree', value: '🚀'.repeat(257) } },
    { requires: ['absent'] }, { requires: ['a', 'a'], extensions: { a: 1 } },
    { extensions: [] }, { records: [] }, { records: [...value.records, ...value.records] },
    ...[{ kind: '' }, { externalId: 'x\n' }, { data: [] }, { observed: 0 }, { type: 'delete' }]
      .map(patch => ({ records: [{ ...value.records[0], ...patch }] })),
  ]) expect(encode(patch), 'invalid')
  for (const hits of ['-0', '2.0', '2e0', '9007199254740992', '2,"h\\u0069ts":1', '"\\ud800"']) {
    expect(encode({}).replace('"hits":2', '"hits":' + hits), 'invalid')
  }
  expect(encode({ records: [...value.records, { ...value.records[0], externalId: 'second' }] }))
  expect(Buffer.concat([Buffer.from([239, 187, 191]), sample]), 'invalid')
  expect('{"format":"future","number":0.0}', 'invalid')
  const padded = Buffer.alloc(32 * 1024 * 1024, 32)
  sample.copy(padded)
  expect(padded)
  expect(Buffer.concat([padded, Buffer.from(' ')]), 'invalid')
  expect(Buffer.concat([sample, Buffer.from([255])]), 'invalid')
  for (const depth of [46, 47]) {
    const nested = encode({ extensions: { nested: '[' } }).replace('"["', '['.repeat(depth) + ']'.repeat(depth))
    expect(nested, depth === 46 ? 'ok' : 'invalid')
  }
  // New issuers can add metadata. Both intermediate relays must
  // preserve even whitespace and fields a local evaluator cannot use.
  const next = { extensions: { precision: 'millis', branch: { hits: 3 } } }
  const bytes = Buffer.from('  ' + encode(next) + '\n')
  for (const path of [[future, old, future], [old, future, old]]) {
    const relayed = path.reduce((input, [bin, ...args]) =>
      execFileSync(bin, [...args, 'relay'], { input, cwd }), bytes)
    assert.deepEqual(relayed, bytes)
    expect(relayed)
  }
  // Old optional values predate the newer definition of precision.
  for (const precision of [null, 6, 'ms', { raw: true }]) {
    const legacy = encode({ extensions: { precision } })
    expect(legacy)
    assert.equal(execFileSync(future[0], [...future.slice(1), 'relay'], { cwd, input: legacy }).toString(), legacy)
    expect(encode({ extensions: { precision }, requires: ['precision'] }), 'unsupported', 'invalid')
  }
  const required = encode({ ...next, requires: ['precision'] })
  expect(required, 'unsupported', 'ok')
  const denied = spawnSync(old[0], ['relay'], { cwd, input: required })
  assert.ok(denied.status > 0)
  assert.equal(denied.stdout.length, 0)
  expect(sample)
  return count
}

test('archived v1, prospective reader, mixed relays and rollback', t => {
  const dir = mkdtempDisposableSync(join(tmpdir(), 'portable-observations-'))
  t.after(() => dir.remove())
  for (const [file, hash] of Object.entries({
    'v1.json': '406fe00017241b0879c2b2c33f6af1601d674d61a23dfbcabf988aaf6337459d',
    'frozen.go': '93deb50d9332ba21af2eec1e7105ee8af75f54684d7575e69b378ce84a247097',
  })) assert.equal(digest(read(file)), hash, 'archived compatibility input changed')
  const old = join(dir.path, 'v1')
  execFileSync('go', ['build', '-trimpath', '-o', old, 'frozen.go'], { cwd, timeout: 90000 })
  t.diagnostic(matrix([old], ['python3', '-B', 'future.py']) + ' cross-version cases')
})

test('the observation ledger preserves attempts across replays and reinterpretations', () => {
  const attempts = new Map()
  const ids = new Map()
  function admit(bytes) {
    const packet = JSON.parse(bytes)
    const { scope, portal, connector, issuer, id, attempt } = packet
    const key = JSON.stringify([scope, portal, connector, issuer])
    const hash = digest(bytes)
    const event = key + id
    if (ids.has(event)) return ids.get(event) === hash ? 'retry' : 'conflict'
    const run = key + attempt
    const { state, task, artifact, observed } = packet
    const identity = JSON.stringify([state.scheme, state.value, task, artifact, observed])
    if (attempts.has(run) && attempts.get(run) !== identity) return 'conflict'
    ids.set(event, hash)
    attempts.set(run, identity)
    return 'observed'
  }
  for (let delivery = 0; delivery < 10; delivery++) {
    assert.equal(admit(sample), delivery === 0 ? 'observed' : 'retry')
  }
  assert.equal(admit(encode({})), 'conflict')
  for (const patch of [{ state: { scheme: 'tree', value: 'other' } }, { task: 'f'.repeat(64) },
    { observed: value.observed + 1 }, { artifact: 'c'.repeat(64) }]) {
    assert.equal(admit(encode({ id: 'corrected', ...patch })), 'conflict')
  }
  assert.equal(admit(encode({ procedure: 'coverage.v2' })), 'conflict')
  assert.equal(admit(encode({ id: 'corrected', procedure: 'coverage.v2' })), 'observed')
  assert.equal(attempts.size, 1)
  assert.equal(admit(encode({ id: 'new-run', attempt: 'run-16' })), 'observed')
  assert.equal(attempts.size, 2)
  assert.equal(admit(encode({ scope: 'team-b' })), 'observed')
  assert.equal(attempts.size, 3)
})
