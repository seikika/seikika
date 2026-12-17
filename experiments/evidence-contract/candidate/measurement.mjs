// Independent of scripts/line_coverage.py. Keep all native paths inside this job.
import assert from 'node:assert/strict'
import { readFileSync, lstatSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { digest } from '../alternatives/observation.mjs'
import { crateIds } from './live.mjs'
import { exerciseRetention } from './retention.mjs'

const root = resolve(import.meta.dirname, '../../..')
export const procedure = digest(JSON.stringify([
  'scripts/rust_coverage.py', 'scripts/line_coverage.py',
  'experiments/evidence-contract/candidate/profile.md',
  'experiments/evidence-contract/candidate/measurement.mjs',
].map(path => [path, digest(readFileSync(join(root, path)))])))

export function validate({ hit, total, files, unit }) {
  assert([hit, total, files].every(Number.isSafeInteger))
  assert(hit >= 0 && hit <= total && files > 0 && files <= total && total <= 1e9 && unit === 'line')
  return {
    linePercent: Math.floor((hit * 100 + Math.floor(total / 2)) / total),
    uncoveredLineCount: total - hit,
  }
}

export function extract(bytes, name) {
  const paths = new Map()
  let current
  let inRecord = false
  for (const line of new TextDecoder('utf-8', { fatal: true }).decode(bytes).split('\n')) {
    if (line.startsWith('SF:')) {
      assert(!inRecord)
      inRecord = true
      const file = line.slice(3)
      const rel = file.startsWith(root + '/') ? file.slice(root.length + 1) : file
      if (rel.startsWith('crates/' + name + '/src/') && rel.endsWith('.rs')) {
        assert(resolve(root, rel) === root + '/' + rel)
        if (!paths.has(rel)) paths.set(rel, new Map())
        current = paths.get(rel)
      }
    } else if (line === 'end_of_record') {
      assert(inRecord)
      inRecord = false
      current = undefined
    } else if (current && line.startsWith('DA:')) {
      const [, number, hits] = /^DA:([1-9]\d*),(\d+)$/.exec(line)
      assert(Number.isSafeInteger(+number) && Number.isSafeInteger(+hits))
      current.set(+number, Boolean(+hits) || current.get(+number) === true)
    }
  }
  assert(!inRecord)
  let total = 0
  let hit = 0
  let files = 0
  const missed = []
  for (const [file, counts] of paths) {
    if (counts.size) files++
    total += counts.size
    const gaps = []
    for (const [n, covered] of counts) {
      if (covered) hit++
      else gaps.push(n)
    }
    gaps.sort((a, b) => a - b)
    for (let i = 0; i < gaps.length; i++) {
      const from = gaps[i]
      while (gaps[i+1] === gaps[i] + 1) i++
      missed.push(file + ':' + from + (from === gaps[i] ? '' : '-' + gaps[i]))
    }
  }
  const facts = { hit, total, files, unit: 'line' }
  return { facts, missed, ...validate(facts) }
}

export function project(receipt, row, bytes) {
  const { name, path, tool, uncoveredLines, linePercent, uncoveredLineCount } = row.data
  assert(crateIds.includes(row.externalId) && row.externalId === 'crate:' + name)
  assert(path === 'crates/' + name && tool === 'llvm-cov')
  const result = extract(bytes, name)
  assert.deepEqual(result.missed, uncoveredLines)
  assert(result.linePercent === linePercent && result.uncoveredLineCount === uncoveredLineCount)
  return {
    version: 2, source: 'seikika-self-portal', id: receipt.attempt + ':' + row.externalId,
    subject: row.externalId, revision: receipt.subject, observed: Date.parse(row.observed_at) / 1000,
    task: receipt.task, native: digest(bytes), procedure, kind: 'coverage', facts: result.facts,
  }
}

function load(dir, id) {
  const path = join(dir, 'lcov', id.slice(6) + '.lcov')
  const stat = lstatSync(path)
  assert(stat.isFile() && stat.size <= 64 * 1024 * 1024)
  return readFileSync(path)
}

// The capture step pins its original Python summaries before the independent
// Node projection and transport. Include context even when two verdicts agree.
function binding(subject, id, revision, observed, task, native, summary) {
  return [subject, id, revision, observed, task, native, summary.linePercent, summary.uncoveredLineCount]
}

export function provenance(values) {
  return digest(JSON.stringify([procedure, values.map(v =>
    binding(v.subject, v.id, v.revision, v.observed, v.task, v.native, validate(v.facts)))]))
}

export function capturePin(dir) {
  const receipt = JSON.parse(readFileSync(join(dir, 'rust-coverage.json')))
  const bindings = crateIds.map(id => {
    const record = receipt.records.find(r => r.externalId === id)
    return binding(id, receipt.attempt + ':' + id, receipt.subject, Date.parse(record.observed_at) / 1000,
      receipt.task, digest(load(dir, id)), record.data)
  })
  return digest(JSON.stringify([procedure, bindings]))
}

export function measure(dir, receipt, expected) {
  let retention
  const values = crateIds.map(id => {
    const row = receipt.records.find(r => r.externalId === id)
    const bytes = load(dir, id)
    const value = project(receipt, row, bytes)
    if (id === 'crate:seikika-secrets') {
      retention = exerciseRetention(bytes, copy => assert.deepEqual(project(receipt, row, copy), value))
    }
    return value
  })
  if (expected !== undefined) assert.equal(provenance(values), expected)
  return { values, retention }
}

if (import.meta.main) {
  const dir = process.argv[2]
  console.log(capturePin(dir))
}
