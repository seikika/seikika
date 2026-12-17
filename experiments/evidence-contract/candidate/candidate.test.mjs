import assert from 'node:assert/strict'
import { mkdtempDisposableSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'
import { digest } from '../alternatives/observation.mjs'
import { crateIds } from './live.mjs'
import { extract, validate, project, provenance } from './measurement.mjs'
import { compareFiles, replay, decision } from './shadow.mjs'

const revision = 'a'.repeat(40)
const now = 1800000000
const name = 'seikika-org'
const raw = Buffer.from('SF:crates/seikika-org/src/lib.rs\nDA:1,0\nDA:2,1\nend_of_record\n')
const record = { externalId: 'crate:' + name, observed_at: '2027-01-15T08:00:00Z',
  data: { tool: 'llvm-cov', name, path: 'crates/' + name, linePercent: 50,
    uncoveredLineCount: 1, uncoveredLines: ['crates/seikika-org/src/lib.rs:1'] } }
const receipt = { task: 'b'.repeat(64), subject: revision, attempt: 'f'.repeat(36) }
const facts = { hit: 1, total: 2, files: 1, unit: 'line' }

test('recompute facts and exact missed lines from retained input before exporting', () => {
  assert.deepEqual(extract(raw, name).facts, facts)
  assert.deepEqual(project(receipt, record, raw).facts, facts)
  for (const patch of [{ linePercent: 100 }, { uncoveredLines: ['crates/seikika-org/src/lib.rs:2'] },
    { uncoveredLineCount: 0 }, { tool: 'other' }]) {
    assert.throws(() => project(receipt, { ...record, data: { ...record.data, ...patch } }, raw))
  }
  assert.throws(() => extract(raw.subarray(0, -10), name))
  assert.throws(() => extract(raw, 'seikika-expr'))
  assert.throws(() => extract(Buffer.from(raw.toString().replace('DA:1,0', 'DA:1,-1')), name))
})

test('merging the same file twice does not double the denominator', () => {
  const other = Buffer.from(raw.toString().replace('DA:1,0', 'DA:1,1'))
  assert.deepEqual(extract(Buffer.concat([raw, other]), name).facts, { ...facts, hit: 2 })
})

test('replay rejects partial, stale, relabeled, mixed and unknown-procedure evidence', () => {
  const one = project(receipt, record, raw)
  const rows = crateIds.map(subject => ({ ...one, subject, id: receipt.attempt + ':' + subject, observed: now }))
  const read = batch => replay(batch, revision, now, provenance(batch))
  assert.equal(read(rows).length, 6)
  assert.throws(() => read(rows.slice(1)))
  assert.throws(() => read(rows.with(1, rows[0])))
  for (const patch of [{ source: 'other' }, { revision: 'c'.repeat(40) }, { observed: now + 1 },
    { observed: now - 7201 }, { task: 'd'.repeat(64) }, { procedure: digest('wrong') },
    { version: 1 }, { id: 'other' }, { kind: 'findings' }]) {
    assert.throws(() => read(rows.with(0, { ...rows[0], ...patch })))
  }
})

test('a rounded 100 does not imply full coverage and incomplete scans cannot pass', () => {
  assert.deepEqual(validate({ ...facts, hit: 999, total: 1000 }), { linePercent: 100, uncoveredLineCount: 1 })
  const incomplete = { version: 2, kind: 'findings', facts: { scanned: 1, count: 0, complete: false } }
  assert.equal(decision(incomplete), 'unknown')
  assert.equal(decision({ ...incomplete, version: 1, facts: { count: 0 } }), 'unknown')
  assert.equal(decision({ ...incomplete, facts: { ...incomplete.facts, complete: true } }), 'pass')
})

test('the capture pin detects uniform substitutions even when projected verdicts agree', () => {
  const one = project(receipt, record, raw)
  const rows = crateIds.map(subject => ({ ...one, subject, id: receipt.attempt + ':' + subject, observed: now }))
  const pin = provenance(rows)
  assert.equal(replay(rows, revision, now, pin).length, 6)
  for (const patch of [{ task: digest('replacement') }, { native: digest('replacement') },
    { observed: now - 1 }, { facts: { ...facts, total: 3 } }]) {
    assert.throws(() => replay(rows.map(row => ({ ...row, ...patch })), revision, now, pin))
  }
})

test('the receiving job reads packet files with Python and detects policy drift', t => {
  const dir = mkdtempDisposableSync(join(tmpdir(), 'observation-files-'))
  t.after(() => dir.remove())
  const one = project(receipt, record, raw)
  const values = crateIds.map(subject => ({ ...one, subject, id: receipt.attempt + ':' + subject, observed: now }))
  const live = crateIds.map(id => ({
    id, linePercent: 50, uncoveredLineCount: 1, reported: 'pass', linesCovered: 'fail', level: 'bronze',
  }))
  const packets = values.map(v => JSON.stringify(v))
  const store = (file, data) => writeFileSync(join(dir.path, file + '.json'), JSON.stringify(data))
  const check = () => compareFiles(dir.path, revision, now, provenance(values))
  store('observation', packets)
  store('live', live)
  assert.deepEqual(check(), { records: 6, reported: 6, bronze: 6, silver: 0 })
  store('live', live.with(0, { ...live[0], level: 'silver' }))
  assert.throws(check, /changed score/)
  store('live', live)
  store('observation', packets.with(0, packets[0] + ' '))
  assert.throws(check)
})
