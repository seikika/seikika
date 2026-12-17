import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { DatabaseSync } from 'node:sqlite'
import { generateKeyPairSync, sign } from 'node:crypto'
import { mkdtempSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import test from 'node:test'
import { Ledger } from './admission.mjs'
import { digest, intent, negotiate } from './wire.mjs'

const scope = ['tenant', 'portal', 'child', 'connector', 'account', 'checks']
const now = 2000
const key = generateKeyPairSync('ed25519')
const second = generateKeyPairSync('ed25519')
const authority = (producer, pair, address = scope) => ({
  scope: address, producer, key: pair.publicKey, modes: ['observe', 'upsert', 'snapshot', 'delete'],
})
const trust = [authority('worker', key), authority('remote', second)]

function request(generation = 1, mode = 'snapshot', ids = ['a', 'b'], drops = []) {
  return {
    minor: 0, scope, subject: 'window-1', task: digest('pinned environment'), delivery: 'run-' + generation,
    generation, mode, parts: [{ producer: 'worker', measurement: 'm-' + generation, ids }], drops,
  }
}

function seal(body, pair = key) {
  return { body, signature: sign(null, Buffer.from(body), pair.privateKey) }
}

function part(plan, index = 0, changes = {}, pair = key) {
  const rows = plan.parts[index].ids.map(id => ({
    id, at: now, value: plan.mode === 'delete' ? null : id === 'a' ? 0 : 100,
  }))
  return seal(JSON.stringify({
    version: [0, 0], requires: [], intent: intent(plan), index, status: 'complete', captured: now, rows,
    extensions: {}, ...changes,
  }), pair)
}

function open(path = ':memory:') {
  return new Ledger(path, { trust, now, maxAge: 60 })
}

test('retries and identical independent observations have distinct semantics', () => {
  const db = open()
  const first = request()
  const packets = [part(first)]
  assert.equal(db.accept(first, packets), 'accepted')
  assert.equal(db.accept(first, packets), 'retry')
  assert.throws(() => db.accept(first, [part(first, 0, { extensions: { label: 1 } })]), /conflict/)
  const next = request(2)
  db.accept(next, [part(next)])
  assert.equal(db.accept(first, packets), 'retry')
  assert.deepEqual(db.view(scope), { a: 0, b: 100 })
  assert.equal(db.history(scope).length, 2)
  const replay = { ...request(3), delivery: first.delivery }
  assert.throws(() => db.accept(replay, [part(replay)]), /conflict/)
})

test('independent shard identities, exact membership and ordering', () => {
  const db = open()
  const p = request(1, 'upsert', ['a'])
  p.parts.push({ producer: 'remote', measurement: 'r-1', ids: ['b'] })
  const a = part(p)
  const b = part(p, 1, {}, second)
  for (const parts of [[a], [a, a], [a, b, b], [a, part(p, 1)],
    [b, part(p, 0, { rows: [] })], [b, part(p, 0, { rows: JSON.parse(b.body).rows })]]) {
    assert.throws(() => db.accept(p, parts))
    assert.deepEqual(db.view(scope), {})
  }
  db.accept(p, [b, a])
  assert.equal(db.accept(p, [a, b]), 'retry')
  assert.deepEqual(db.view(scope), { a: 0, b: 100 })
})

test('signed bytes bind every policy dimension, including upstream account and source window', () => {
  const p = request()
  const original = part(p)
  const db = open()
  for (const item of scope.keys()) {
    const foreign = scope.with(item, 'foreign')
    assert.throws(() => db.accept({ ...p, scope: foreign }, [original]))
    assert.throws(() => db.accept({ ...p, scope: foreign }, [part({ ...p, scope: foreign })]))
  }
  for (const edit of [{ subject: 'window-2' }, { task: digest('other tools') },
    { delivery: 'new' }, { generation: 2 }, { mode: 'observe' }, { drops: ['b'] }]) {
    assert.throws(() => db.accept({ ...p, ...edit }, [original]))
  }
  assert.throws(() => db.accept(p, [{ ...original, body: original.body.replace('100', '101') + ' ' }]))
  assert.throws(() => db.accept(p, [part(p, 0, {}, second)]))
  assert.deepEqual(db.history(scope), [])
})

test('version negotiation, bounded decoding, completion and row freshness fail closed', () => {
  const db = open()
  const p = request(1, 'observe', ['a'])
  const row = { id: 'a', at: now, value: 0 }
  const invalid = [{ captured: now - 61 }, { captured: now + 1 }, { version: [0, 2] }, { status: 'partial' }, { extra: true }, { version: [1, 0] },
    { requires: ['unknown'] }, { rows: [row, row] },
    ...[{ at: now - 61 }, { at: now + 1 }, { value: null }, { value: 101 }, { extra: 1 }]
      .map(change => ({ rows: [{ ...row, ...change }] }))]
  for (const change of invalid) assert.throws(() => db.accept(p, [part(p, 0, change)]))
  assert.throws(() => db.accept(p, [seal(part(p).body.replace('{', '{"status":"partial",'))]))
  assert.throws(() => db.accept(p, [seal(' '.repeat(1_048_577))]))
  p.minor = negotiate([[0, 1], [1]])
  assert.throws(() => db.accept(p, [part(p)]), /unsupported version/)
  const future = part(p, 0, { version: [0, 1], extensions: { ticket: 'opaque' } })
  db.policy.minor = 0
  assert.throws(() => db.accept(p, [future]), /unsupported version/)
  db.policy.minor = 1
  db.accept(p, [future])
  assert.deepEqual(db.view(scope), {})
  assert.equal(db.history(scope)[0].bodies[0], future.body)
})

test('incomplete inventories and unapproved deletions cannot erase current data', () => {
  const db = open()
  const apply = p => db.accept(p, [part(p)])
  apply(request())
  apply(request(2, 'upsert', ['c']))
  assert.throws(() => apply(request(3, 'snapshot', ['b'])), /drops/)
  assert.throws(() => apply(request(3, 'snapshot', [])), /drops/)
  assert.throws(() => apply(request(3, 'delete', ['b'])), /drops/)
  assert.deepEqual(db.view(scope), { a: 0, b: 100, c: 100 })
  apply(request(3, 'delete', ['b'], ['b']))
  assert.deepEqual(db.view(scope), { a: 0, c: 100 })
  apply(request(4, 'snapshot', [], ['a', 'c']))
  assert.deepEqual(db.view(scope), {})
  assert.throws(() => apply(request(3, 'snapshot', ['a'])))
})

test('federation scopes stay separate and revocation and expiry affect existing projections', () => {
  const db = open()
  const foreign = scope.with(0, 'other')
  db.policy.trust = [...trust, authority('worker', key, foreign)]
  const p = request()
  const mirror = { ...request(1, 'snapshot', ['a']), scope: foreign }
  for (const plan of [p, mirror]) db.accept(plan, [part(plan)])
  assert.deepEqual(db.view(foreign), { a: 0 })
  db.policy.trust = [{ ...trust[0], modes: ['observe'] }]
  assert.throws(() => db.view(scope), /unauthorized/)
  assert.throws(() => db.accept(p, [part(p)]), /unauthorized/)
  db.policy.trust = trust
  db.policy.now += 61
  assert.throws(() => db.view(scope), /stale/)
  assert.throws(() => db.view(foreign), /unauthorized/)
})

test('a crash before commit, restart, stale writer, compensating generation and pruning', t => {
  const dir = mkdtempSync(join(tmpdir(), 'seikika-contract-'))
  t.after(() => rmSync(dir, { recursive: true }))
  const file = join(dir, 'trial.db')
  let db = open(file)
  const p = request()
  const change = request(2, 'snapshot', ['b'], ['a'])
  db.accept(p, [part(p)])
  assert.throws(() => db.accept(change, [part(change)], () => { throw Error('interrupted') }), /interrupted/)
  db.close()
  db = open(file)
  assert.deepEqual(db.view(scope), { a: 0, b: 100 })
  db.accept(change, [part(change)])
  assert.deepEqual(db.view(scope), { b: 100 })
  const stale = { ...request(2), delivery: 'late' }
  assert.throws(() => db.accept(stale, [part(stale)]), /generation/)
  const restored = request(3)
  db.accept(restored, [part(restored)])
  db.prune(scope)
  db.close()
  db = open(file)
  assert.deepEqual(db.view(scope), { a: 0, b: 100 })
  assert.equal(db.history(scope).length, 1)
  assert.equal(db.accept(p, [part(p)]), 'retry')
  db.close()
})

test('even an empty inventory expires and byte-array signatures survive a round trip', () => {
  const db = open()
  const p = request()
  const { body, signature } = part(p)
  db.accept(p, [{ body, signature: new Uint8Array(signature) }])
  assert.deepEqual(db.view(scope), { a: 0, b: 100 })
  const empty = request(2, 'snapshot', [], ['a', 'b'])
  db.accept(empty, [part(empty)])
  db.policy.now += 61
  assert.throws(() => db.view(scope), /stale/)
  assert.throws(() => db.accept(empty, [part(empty)]), /stale/)
  const fresh = request(3, 'snapshot', [])
  const renewed = { ...fresh, parts: empty.parts }
  const stamp = { captured: db.policy.now }
  assert.throws(() => db.accept(renewed, [part(renewed, 0, stamp)]), /conflicting measurement/)
  db.accept(fresh, [part(fresh, 0, stamp)])
  assert.deepEqual(db.view(scope), {})
})

test('deltas need a fresh compatible base and ordered observations', () => {
  const db = open()
  const first = request()
  db.accept(first, [part(first)])
  const delta = request(2, 'upsert', ['a'])
  for (const field of [{ task: digest('upgraded') }, { subject: 'different' }]) {
    const changed = { ...delta, ...field }
    assert.throws(() => db.accept(changed, [part(changed)]), /lineage/)
  }
  const old = part(delta, 0, { rows: [{ id: 'a', value: 100, at: now - 2 }] })
  assert.throws(() => db.accept(delta, [old]), /older/)
  db.policy.now += 61
  const recent = rows => ({ captured: now + 61, rows })
  const a = { id: 'a', at: now + 61, value: 10 }
  assert.throws(() => db.accept(delta, [part(delta, 0, recent([a]))]), /stale/)
  const recover = request(2, 'snapshot', ['a'], ['b'])
  db.accept(recover, [part(recover, 0, recent([a]))])
  assert.deepEqual(db.view(scope), { a: 10 })
})

test('a worker exiting on either side of COMMIT cannot duplicate or half-apply a batch', t => {
  const dir = mkdtempSync(join(tmpdir(), 'seikika-exit-'))
  t.after(() => rmSync(dir, { recursive: true }))
  const file = join(dir, 'exit.db')
  const plan = request()
  const packet = part(plan)
  const program = `
    import { Ledger } from './admission.mjs'
    import { createPublicKey } from 'node:crypto'
    import { readFileSync } from 'node:fs'
    const { file, grant, plan, body, signature, crash } = JSON.parse(readFileSync(0))
    grant.key = createPublicKey(grant.key)
    const db = new Ledger(file, { trust: [grant], now: 2000, maxAge: 60 })
    db.accept(plan, [{ body, signature: Buffer.from(signature, 'base64') }], () => {
      if (crash) process.exit(42)
    })
    process.exit(43)
  `
  const grant = { ...trust[0], key: key.publicKey.export({ type: 'spki', format: 'pem' }) }
  for (const crash of [true, false]) {
    const input = JSON.stringify({ plan, file, grant, body: packet.body, crash,
      signature: packet.signature.toString('base64') })
    const result = spawnSync(process.execPath, ['--input-type=module', '-e', program],
      { input, cwd: import.meta.dirname, timeout: 10000 })
    assert.equal(result.status, crash ? 42 : 43, result.stderr?.toString())
    const db = open(file)
    assert.equal(db.history(scope).length, crash ? 0 : 1)
    if (!crash) assert.equal(db.accept(plan, [packet]), 'retry')
    db.close()
  }
})

test('a partial or cross-tenant restore fails closed', t => {
  const dir = mkdtempSync(join(tmpdir(), 'seikika-restore-'))
  t.after(() => rmSync(dir, { recursive: true }))
  const file = join(dir, 'restore.db')
  const db = open(file)
  const foreign = scope.with(0, 'other')
  db.policy.trust = [...trust, authority('worker', key, foreign)]
  const other = { ...request(1, 'snapshot', ['private']), scope: foreign }
  for (const plan of [request(), request(2, 'upsert', ['c']), other]) db.accept(plan, [part(plan)])
  const damage = new DatabaseSync(file)
  damage.exec('BEGIN; DELETE FROM samples')
  assert.equal(db.samples(scope), 2)
  damage.exec('ROLLBACK')
  damage.prepare('DELETE FROM samples WHERE scope=?').run(JSON.stringify(foreign))
  assert.throws(() => db.view(foreign), /missing measurements/)
  assert.throws(() => db.accept(other, [part(other)]), /missing measurements/)
  damage.exec('UPDATE batches SET payload=NULL WHERE generation=2')
  assert.throws(() => db.view(scope), /missing batch/)
  damage.prepare('UPDATE batches SET payload=(SELECT payload FROM batches WHERE scope=?) WHERE generation=2')
    .run(JSON.stringify(foreign))
  assert.throws(() => db.view(scope), /inconsistent archive/)
  damage.close()
  db.close()
})

test('an old delta cannot resurrect a removed id or use a malformed grant', () => {
  const db = open()
  const first = request()
  db.policy.trust = [{ ...trust[0], modes: 'no-snapshot' }]
  assert.throws(() => db.accept(first, [part(first)]), /unauthorized/)
  db.policy.trust = trust
  db.accept(first, [part(first)])
  const empty = request(2, 'snapshot', [], ['a', 'b'])
  db.accept(empty, [part(empty)])
  const stale = request(3, 'upsert', ['a'])
  assert.throws(() => db.accept(stale, [part(stale, 0, { rows: [{ id: 'a', value: 100, at: now - 1 }] })]), /older/)
})

test('delivery is independent of measurement, even after repartitioning and pruning', () => {
  const db = open()
  const p = request()
  db.accept(p, [part(p)])
  const copy = request(2)
  copy.parts = ['b', 'a'].map(id => ({ ...p.parts[0], ids: [id] }))
  db.policy.now++
  const inconsistent = part(copy, 1, { captured: now + 1 })
  assert.throws(() => db.accept(copy, [part(copy), inconsistent]), /inconsistent measurement time/)
  db.accept(copy, [part(copy), part(copy, 1)])
  db.prune(scope)
  assert.equal(db.samples(scope), 1)
  const conflict = { ...request(3), parts: p.parts }
  const altered = JSON.parse(part(conflict).body)
  altered.rows[0].value = 1
  assert.throws(() => db.accept(conflict, [seal(JSON.stringify(altered))]), /conflicting measurement/)
  const fresh = request(3)
  db.accept(fresh, [part(fresh)])
  assert.equal(db.samples(scope), 2)
})

// Simulate a paged provider. A separately scheduled roster prevents a convincing
// but truncated last page from silently certifying the disappearance of an ID.
test('paged SaaS aggregation pins the window, source account, cursor chain and exact inventory', () => {
  const db = open()
  const p = request(1, 'snapshot', ['a'])
  p.parts.push({ ...p.parts[0], ids: ['b'] })
  const page = (index, cursor, next) => ({
    cursor, next, account: 'account', window: p.subject, rows: JSON.parse(part(p, index).body).rows,
  })
  const publish = pages => {
    let expected = 'start'
    const visited = new Set()
    const packets = pages.map(({ cursor, next, account, window, rows }, index) => {
      assert(expected && expected === cursor && !visited.has(cursor))
      assert(account === p.scope[4] && window === p.subject)
      visited.add(cursor)
      expected = next
      return part(p, index, { rows })
    })
    assert.equal(expected, null)
    return db.accept(p, packets)
  }
  const a = page(0, 'start', 'more')
  const b = page(1, 'more', null)
  for (const invalid of [[a], [{ ...a, next: null }], [a, a], [a, { ...b, next: 'more' }],
    [a, { ...b, account: 'other' }], [a, { ...b, window: 'next' }], [a, { ...b, rows: a.rows }]]) {
    assert.throws(() => publish(invalid))
    assert.equal(db.samples(scope), 0)
  }
  assert.equal(publish([a, b]), 'accepted')
  assert.equal(db.samples(scope), 1)
  assert.deepEqual(db.view(scope), { a: 0, b: 100 })
})

test('a delegated child may append observations but cannot replace the parent inventory', () => {
  const db = open()
  db.policy.trust = [trust[0], { ...trust[1], modes: ['observe'] }]
  const parent = request()
  db.accept(parent, [part(parent)])
  const incoming = request(2, 'observe', ['c'])
  incoming.parts[0].producer = 'remote'
  const overwrite = { ...incoming, mode: 'snapshot', drops: ['a', 'b'] }
  assert.throws(() => db.accept(overwrite, [part(overwrite, 0, {}, second)]), /unauthorized/)
  db.accept(incoming, [part(incoming, 0, {}, second)])
  assert.deepEqual(db.view(scope), { a: 0, b: 100 })
  db.prune(scope)
  assert.equal(db.history(scope).length, 1)
})

test('negotiate the highest common minor and require a checkpoint after 32 updates', () => {
  assert.equal(negotiate([[0, 1], [1, 0], [0]]), 0)
  assert.equal(negotiate([[1, 0], [0, 1]]), 1)
  assert.throws(() => negotiate([[0], [1]]), /no common draft/)
  const db = open()
  for (let generation = 1; generation <= 32; generation++) {
    const p = request(generation, 'upsert')
    db.accept(p, [part(p)])
  }
  const blocked = request(33, 'upsert')
  assert.throws(() => db.accept(blocked, [part(blocked)]), /full snapshot/)
  const checkpoint = request(33)
  db.accept(checkpoint, [part(checkpoint)])
  db.prune(scope)
  assert.equal(db.history(scope).length, 1)
})
