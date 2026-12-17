// Compare projections of an existing private capture. No collector runs here.
import assert from 'node:assert/strict'
import { generateKeyPairSync, sign } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { Ledger } from './admission.mjs'
import { canonical, digest, intent } from './wire.mjs'

function scalar(name) {
  if (name === 'maintainer-python') return data => data.active === 0 ? 100 : 0
  if (name === 'maintainer-shell') return data => data.formatted && !data.findings.length ? 100 : 0
  return data => data.linePercent
}

const unix = stamp => Date.parse(stamp) / 1000

export function compare(name, receipt, expected, now, project = scalar(name), maxAge = 7200) {
  const { task, subject, attempt, observedAt, records } = receipt
  assert.equal(receipt.status, 'completed')
  const [kind] = Object.keys(expected)
  assert.equal(Object.keys(expected).length, 1)
  const scope = ['trial', 'repo', 'root', name, 'build', kind]
  const { publicKey, privateKey } = generateKeyPairSync('ed25519')
  const trust = [{ producer: name, scope, key: publicKey, modes: ['snapshot'] }]
  const db = new Ledger(':memory:', { trust, now, maxAge })
  try {
    // Hash arbitrary path-like external IDs into the portable label alphabet.
    const ids = expected[kind].map(digest)
    const plan = { minor: 2, scope, subject, task, delivery: 'shadow', generation: 1,
      mode: 'snapshot', parts: [{ producer: name, measurement: attempt, ids }], drops: [] }
    const rows = records.map(record => {
      assert.equal(record.type, 'record')
      assert.equal(record.kind, kind)
      return { id: digest(record.externalId), at: unix(record.observed_at ?? observedAt), value: project(record.data) }
    })
    // Bind the full native material, including paths and findings, by content digest.
    const native = JSON.stringify(records)
    const body = canonical({ version: [0, 2], requires: [], intent: intent(plan), index: 0,
      status: 'complete', captured: unix(observedAt), rows, extensions: { native: digest(native) } })
    const packet = { body, signature: sign(null, Buffer.from(body), privateKey) }
    assert.equal(db.accept(plan, [packet]), 'accepted')
    const stored = JSON.parse(db.history(scope)[0].bodies[0])
    assert.equal(stored.extensions.native, digest(native))
    assert.deepEqual(stored.rows, rows)
    const view = db.view(scope)
    for (const threshold of [50, 80, 100]) {
      const direct = records.filter(r => project(r.data) < threshold).map(r => r.externalId)
      const replay = records.filter(r => view[digest(r.externalId)] < threshold).map(r => r.externalId)
      assert.deepEqual(replay, direct)
    }
    return { name, records: rows.length, failedAt100: rows.filter(row => row.value < 100).length,
      bytes: Buffer.byteLength(body), nativeBytes: Buffer.byteLength(native) }
  } finally {
    db.close()
  }
}

const kinds = {
  'js-coverage': 'js-coverage', 'maintainer-python': 'maintainer-python',
  'maintainer-shell': 'file', 'py-coverage': 'package-coverage', 'rust-coverage': 'crate-coverage',
}

export function checkSource(source, raw, checkout, now) {
  const { connector, expected, task, parts, maxAgeSeconds } = source
  assert.equal(source.component, '.')
  assert.equal(source.subject, checkout)
  assert.equal(parts.length, 1)
  assert.deepEqual(Object.keys(expected), [kinds[connector]])
  assert(Number.isInteger(maxAgeSeconds) && maxAgeSeconds > 0 && maxAgeSeconds <= 7200)
  const [part] = parts
  assert.equal(part.path, connector + '.json')
  assert.equal(part.producer, 'seikika-self-portal')
  assert.equal(digest(raw), part.sha256)
  const receipt = JSON.parse(raw)
  assert.equal(receipt.format, 'internal-self-receipt')
  assert.equal(receipt.producer, part.producer)
  assert.equal(receipt.attempt, part.attempt)
  assert.equal(receipt.subject, checkout)
  assert.equal(receipt.task, task)
  return compare(connector, receipt, expected, now, scalar(connector), maxAgeSeconds)
}

export function shadow(directory, pin, revision, onVerified = () => {}) {
  assert(directory && pin, 'both the directory and plan digest are required')
  const plan = readFileSync(join(directory, 'plan.json'))
  assert.equal(digest(plan), pin)
  const { sources, checkout, format, portal, root, job } = JSON.parse(plan)
  assert.equal(format, 'internal-self-plan')
  assert.equal(portal, 'seikika')
  assert.equal(root, join(import.meta.dirname, '../..'))
  assert.deepEqual(job, ['GITHUB_RUN_ID', 'GITHUB_RUN_ATTEMPT', 'GITHUB_JOB'].map(k => process.env[k] ?? ''))
  assert.equal(checkout, revision, 'capture revision differs from trial')
  assert.deepEqual(sources.map(s => s.connector).sort(), Object.keys(kinds).sort())
  const now = Math.floor(Date.now() / 1000)
  return sources.map(source => {
    const raw = readFileSync(join(directory, source.connector + '.json'))
    const result = checkSource(source, raw, checkout, now)
    onVerified(source.connector, raw)
    return result
  })
}
