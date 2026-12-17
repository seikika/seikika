import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { compare, checkSource } from './shadow.mjs'
import { digest } from './wire.mjs'

const read = name => readFileSync(new URL(name, import.meta.url))
const now = 1735689600
const stamp = '2025-01-01T00:00:00Z'

test('an exported npm package must match the pinned dependency, including its content integrity', () => {
  const registry = JSON.parse(read('fixtures/npm.json'))
  const lock = JSON.parse(read('fixtures/playwright-lock.json'))
  const rows = registry.map(entry => {
    const pinned = lock.packages['node_modules/' + entry.name]
    assert.equal(pinned.version, entry.version)
    assert.equal(pinned.integrity, entry['dist.integrity'])
    return { type: 'record', kind: 'version', externalId: entry.name, data: entry }
  })
  const receipt = { task: digest('npm-integrity'), subject: 'playwright-ci', attempt: 'export',
    observedAt: stamp, status: 'completed', records: rows }
  const expected = { version: Object.keys(lock.packages).filter(Boolean).map(id => id.split('/').at(-1)) }
  const result = compare('npm', receipt, expected, now, entry =>
    entry['dist.integrity'] === lock.packages['node_modules/' + entry.name].integrity ? 100 : 0)
  assert.equal(result.records, 2)
})

test('a failing finding survives admission, a late report cannot renew its age', () => {
  const record = { type: 'record', kind: 'lint', externalId: 'file with spaces.py', data: { active: 2 } }
  const receipt = { task: digest('lint'), subject: 'rev', attempt: 'lint-1',
    observedAt: stamp, status: 'completed', records: [record] }
  const expected = { lint: [record.externalId] }
  const result = compare('maintainer-python', receipt, expected, now)
  assert.equal(result.failedAt100, 1)
  assert.throws(() => compare('maintainer-python', receipt, { lint: ['other'] }, now))
  record.observed_at = '2024-12-31T21:00:00Z'
  assert.throws(() => compare('maintainer-python', receipt, expected, now), /stale/)
})

test('the shadow comparison requires a single in-scope part and honors a shorter expiry', () => {
  const record = { type: 'record', kind: 'js-coverage', externalId: 'lib', data: { linePercent: 70 } }
  const receipt = { format: 'internal-self-receipt', producer: 'seikika-self-portal',
    status: 'completed', task: digest('js'), subject: 'revision', attempt: 'a', observedAt: stamp, records: [record] }
  const raw = Buffer.from(JSON.stringify(receipt))
  const part = { path: 'js-coverage.json', producer: receipt.producer, attempt: receipt.attempt, sha256: digest(raw) }
  const source = { connector: 'js-coverage', component: '.', subject: receipt.subject, task: receipt.task,
    expected: { 'js-coverage': ['lib'] }, parts: [part], maxAgeSeconds: 30 }
  const verify = (change, elapsed = 0) => checkSource({ ...source, ...change }, raw, 'revision', now + elapsed)
  assert.equal(verify({}, 30).records, 1)
  assert.throws(() => verify({}, 31), /stale/)
  for (const edit of [{ parts: [part, part] }, { component: 'other' }, { subject: 'different' },
    { parts: [{ ...part, producer: 'foreign' }] }, { parts: [{ ...part, path: 'different' }] },
    { expected: { unknown: ['lib'] } }, { maxAgeSeconds: 7201 }]) assert.throws(() => verify(edit))
})
