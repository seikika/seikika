import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { generateKeyPairSync, sign } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import test from 'node:test'
import { fileURLToPath } from 'node:url'
import { Ledger } from './admission.mjs'
import { digest, negotiate } from './wire.mjs'

const encoder = fileURLToPath(new URL('./producer.py', import.meta.url))
const scope = ['project', 'repo', 'root', 'rust-coverage', 'build', 'crate-coverage']
const key = generateKeyPairSync('ed25519')
const producer = 'adapter'
const trust = [{ producer, scope, key: key.publicKey, modes: ['snapshot'] }]

function fromPython(plan, receipt, index) {
  const body = execFileSync('python3', ['-B', encoder], {
    input: JSON.stringify({ plan, receipt, index }), encoding: 'utf8',
  })
  return { body, signature: sign(null, Buffer.from(body), key.privateKey) }
}

function replay(receipt, ids, now) {
  const { attempt, task, subject } = receipt
  const db = new Ledger(':memory:', { trust, now, maxAge: 7200 })
  const parts = ids.map(id => ({ producer, measurement: attempt, ids: [id] }))
  const plan = { minor: negotiate([[0], [1, 0]]), scope, subject, task, delivery: 'publish', generation: 1, mode: 'snapshot', parts, drops: [] }
  const packets = parts.map((_, index) => fromPython(plan, receipt, index))
  assert.throws(() => db.accept(plan, packets.slice(1)))
  assert.equal(db.accept(plan, packets.toReversed()), 'accepted')
  assert.equal(db.accept(plan, packets), 'retry')
  assert.equal(db.history(scope).length, 1)
  assert.equal(db.samples(scope), 1)
  const measured = Object.fromEntries(receipt.records.map(r => [r.externalId, Date.parse(r.observed_at) / 1000]))
  for (const packet of packets) {
    const [row] = JSON.parse(packet.body).rows
    assert.equal(row.at, measured[row.id])
  }
  assert.deepEqual(db.view(scope), Object.fromEntries(
    receipt.records.map(row => [row.externalId, row.data.linePercent])))
  db.close()
  return packets[0].body
}

test('Python producer and Node reader agree on the draft 0.0 vector', () => {
  const receipt = {
    format: 'internal-self-receipt', producer: 'seikika-self-portal',
    subject: 'revision', task: '0'.repeat(64), attempt: 'first', observedAt: '2026-01-01T00:00:00Z',
    status: 'completed', records: [{ type: 'record', observed_at: '2025-12-31T23:59:59Z',
      externalId: 'lib', kind: 'crate-coverage', data: { linePercent: 83 } }],
  }
  assert.equal(replay(receipt, ['lib'], 1767225601),
    '{"version":[0,0],"requires":[],"intent":"f97e53fb7af5c6ae92db13572cb0350bfabe9af5f64a18c132083d91b576ad93","index":0,"status":"complete",' +
    '"captured":1767225600,"rows":[{"id":"lib","at":1767225599,"value":83}],"extensions":{}}')
})

const directory = process.env.SEIKIKA_TRIAL_INPUTS
const pin = process.env.SEIKIKA_TRIAL_SHA256
if (directory !== undefined || pin !== undefined) {
  test('compare real CI coverage before and after split delivery', () => {
    assert(directory && pin, 'supply both the private directory and plan digest')
    const bytes = readFileSync(join(directory, 'plan.json'))
    assert.equal(digest(bytes), pin, 'changed plan')
    const { sources } = JSON.parse(bytes)
    const rust = sources.find(source => source.connector === 'rust-coverage')
    const raw = readFileSync(join(directory, 'rust-coverage.json'))
    assert.equal(digest(raw), rust.parts[0].sha256)
    const receipt = JSON.parse(raw)
    assert.equal(receipt.attempt, rust.parts[0].attempt)
    assert.equal(receipt.task, rust.task)
    assert.equal(receipt.subject, rust.subject)
    replay(receipt, rust.expected['crate-coverage'], Math.floor(Date.now() / 1000))
  })
}
