// Synthetic edge cases, two checked-in exports and optional verified pilot
// receipts. Only names and the questions exercised go into the report.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { digest } from './observation.mjs'

const fixture = name => readFileSync(new URL('../fixtures/' + name + '.json', import.meta.url))
const instant = minute => new Date(Date.UTC(2026, 0, 1, 0, minute)).toISOString()

function scenario(name, question, raw, project, facts, context = {}) {
  const native = Buffer.isBuffer(raw) ? raw : Buffer.from(JSON.stringify(raw))
  const meta = {
    source: 'urn:example:lab', id: name, subject: 'repo@revision-a', time: instant(0),
    type: 'org.example.' + name + '.v1', mediaType: 'application/json',
    ...context, digest: digest(native),
  }
  return { name, question, input: { meta, facts, native }, project }
}

function coverage(value, minute) {
  const raw = Buffer.from('SF:lib.rs\nLF:100\nLH:' + value + '\nend_of_record\n')
  return scenario('coverage-' + value, 'Compute a percentage from line totals', raw, bytes => {
    const [, total, hit] = /^SF:lib\.rs\nLF:(\d+)\nLH:(\d+)\nend_of_record\n$/.exec(bytes.toString())
    assert(+total > 0 && +hit <= +total)
    return { coverage: +hit * 100 / +total }
  }, { coverage: value }, { time: instant(minute), type: 'org.example.coverage.v1', mediaType: 'text/plain' })
}

function fields(...names) {
  return bytes => {
    const data = JSON.parse(bytes)
    return Object.fromEntries(names.map(k => [k, data[k]]))
  }
}

function exports() {
  const lock = JSON.parse(fixture('playwright-lock'))
  const dependencies = { lock, registry: JSON.parse(fixture('npm')) }
  const actions = fixture('actions')
  const runs = JSON.parse(actions).workflow_runs
  return [
    scenario('dependencies', 'Match the registry digest to the pinned package', dependencies, bytes => {
      const { registry, lock } = JSON.parse(bytes)
      const pins = registry.map(row => {
        const pin = lock.packages['node_modules/' + row.name]
        assert.equal(row['dist.integrity'], pin.integrity)
        assert.equal(row.version, pin.version)
        return [row.name, row.version]
      })
      return { pins }
    }, { pins: Object.entries(lock.packages).filter(([k]) => k).map(([k, v]) => [k.split('/').at(-1), v.version]) }),
    scenario('actions', 'Preserve distinct workflow attempts from one revision', actions, bytes => ({
      attempts: JSON.parse(bytes).workflow_runs.map(r => [r.id, r.run_attempt, r.conclusion]),
    }), { attempts: runs.map(r => [r.id, 1, 'success']) }, {
      subject: runs[0].head_sha, time: new Date(Math.max(...runs.map(r => Date.parse(r.updated_at)))).toISOString(),
    }),
  ]
}

export function corpus() {
  const cases = [76, 82, 91].map(coverage)
  const identity = JSON.parse
  cases.push(
    scenario('ai', 'Preserve uncertainty and the model revision',
      { model: 'model@v3', distribution: [0.75, 0.25], prompt: 'discard' }, fields('model', 'distribution'),
      { model: 'model@v3', distribution: [0.75, 0.25] }),
    scenario('human', 'Keep an abstention distinct from approval',
      { role: 'owner', approved: null }, identity, { role: 'owner', approved: null }),
    scenario('telemetry', 'Keep units and the event window separate from arrival',
      { p99: 0, unit: 'ms', window: [1, 60] }, identity, { p99: 0, unit: 'ms', window: [1, 60] }),
    scenario('compliance', 'Retain the clause revision and exception scope',
      { clause: 'audit@2', exceptions: ['lab'] }, identity, { clause: 'audit@2', exceptions: ['lab'] }),
    ...exports(),
    scenario('derived', 'Reference a specific parent and transformation',
      { parent: cases[0].input.meta, transform: 'round@1' }, identity,
      { parent: cases[0].input.meta, transform: 'round@1' }),
    scenario('long-running', 'Preserve partial progress without implying completion',
      { complete: false, done: 0, total: 10 }, identity, { complete: false, done: 0, total: 10 }),
    scenario('incremental', 'Retain the cursor and explicit empty page',
      { cursor: '00023', items: [] }, identity, { cursor: '00023', items: [] }),
    scenario('privacy', 'Drop a private field from the projection',
      { count: 1, private: 'synthetic-canary' }, fields('count'), { count: 1 }),
    scenario('expiry', 'Carry expiry separately from observation time',
      { until: instant(2), scope: 'trial' }, identity, { until: instant(2), scope: 'trial' }),
  )
  return cases
}

// Input has already passed shadow verification. Compare the full typed rows
// and their clocks in memory. Never copy paths or findings to the report.
export function measured(name, native) {
  const { records, task, observedAt, subject, attempt } = JSON.parse(native)
  return scenario(name, 'Replay a verified pilot receipt', native,
    fields('records', 'task'), { records, task }, {
      source: 'urn:example:pilot:' + name, id: attempt, subject, time: new Date(observedAt).toISOString(),
    })
}
