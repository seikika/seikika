import assert from 'node:assert/strict'
import { existsSync, linkSync, statSync, symlinkSync, unlinkSync, writeFileSync } from 'node:fs'
import test from 'node:test'
import { Archive, exerciseRetention } from './retention.mjs'

const grant = { scope: 'tenant/repo', reader: 'reviewer', consent: true, expires: 20 }
const input = Buffer.from('private-canary')

function archive(t, policy = grant, clock = () => 10) {
  const store = new Archive(policy, clock)
  t.after(() => store.close())
  return store
}

test('the drill reprocesses private bytes and exports only counts and results', () => {
  let calls = 0
  const result = exerciseRetention(input, bytes => {
    assert(bytes.equals(input))
    bytes.fill(0)
    calls++
  })
  assert.equal(calls, 1)
  assert.deepEqual(result, {
    retainedBytes: input.length, replayed: true, denied: 5,
    expired: true, withdrawn: true, unlinked: true,
  })
  assert(input.equals(Buffer.from('private-canary')))
  assert.throws(() => exerciseRetention(input, () => { throw new Error('mismatch') }), /mismatch/)
})

test('consent and expiry are checked before creating a file', t => {
  for (const policy of [{ consent: undefined }, { consent: 'yes' }, { expires: 10 }, { expires: NaN }]) {
    const store = archive(t, { ...grant, ...policy })
    assert.throws(() => store.retain(input))
    assert(!existsSync(store.file))
  }
  assert.throws(() => archive(t).retain(Buffer.alloc(0)))
})

test('expiry removes bytes on sweep even without a read, and a clock rollback cannot resurrect them', t => {
  let now = 10
  const policy = { ...grant }
  const store = archive(t, policy, () => now)
  store.retain(input)
  assert.equal(statSync(store.file).mode & 0o777, 0o600)
  assert.throws(() => store.retain(Buffer.of(1)))
  policy.expires = 30
  now = 20
  store.sweep()
  assert(!existsSync(store.file))
  now = 10
  assert.throws(() => store.read(grant.scope, grant.reader))
  assert.throws(() => store.retain(input))
})

test('no overwrite or replay through links and no cross-scope reads', t => {
  const source = archive(t)
  source.retain(input)
  for (const link of [symlinkSync, linkSync]) {
    const dest = archive(t, { ...grant, scope: '../other' })
    link(source.file, dest.file)
    assert.throws(() => dest.retain(Buffer.of(1)))
    unlinkSync(dest.file)
    dest.retain(input)
    unlinkSync(dest.file)
    link(source.file, dest.file)
    assert.throws(() => dest.read('../other', grant.reader))
    unlinkSync(dest.file)
  }
  assert(source.read(grant.scope, grant.reader).equals(input))
})

test('a corrupt file or invalid clock cannot yield a successful replay', t => {
  let now = 10
  const store = archive(t, grant, () => now)
  store.retain(input)
  now = NaN
  assert.throws(() => store.read(grant.scope, grant.reader))
  now = 11
  writeFileSync(store.file, Buffer.alloc(input.length))
  assert.throws(() => store.read(grant.scope, grant.reader))
})
