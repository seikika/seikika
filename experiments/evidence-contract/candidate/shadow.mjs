// Consume data only. This experiment cannot populate a product report.
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { crateIds, compareLive } from './live.mjs'
import { procedure, provenance, validate } from './measurement.mjs'

export function decision({ kind, version, facts }) {
  if (kind !== 'findings' || version !== 2 || facts.complete !== true) return 'unknown'
  return facts.count === 0 ? 'pass' : 'fail'
}

// Caller supplies decoded records from a strictly validated transport.
export function replay(values, revision, now, expected) {
  assert.equal(values.length, crateIds.length)
  assert.equal(provenance(values), expected)
  const prefix = values[0].id.slice(0, 36)
  const task = values[0].task
  assert(/^[a-f0-9-]{36}$/.test(prefix))
  return values.map((record, index) => {
    const { version, source, id, subject, observed, kind, facts } = record
    assert(version === 2 && source === 'seikika-self-portal' && kind === 'coverage')
    assert(record.revision === revision && record.procedure === procedure && record.task === task)
    assert(subject === crateIds[index] && id === prefix + ':' + subject)
    assert(observed <= now && now - observed <= 7200)
    return { id: subject, ...validate(facts) }
  })
}

export function compareFiles(dir, revision, now, expected) {
  const packets = JSON.parse(readFileSync(join(dir, 'observation.json')))
  assert(Array.isArray(packets) && packets.length === crateIds.length)
  const requests = packets.map(packet => {
    assert(typeof packet === 'string' && packet.length <= 2048)
    return JSON.stringify({ op: 'read', max: 2, packet })
  })
  const output = execFileSync('python3', ['-B', join(import.meta.dirname, 'client.py')], {
    input: requests.join('\n') + '\n', encoding: 'utf8', timeout: 10000,
  })
  const values = output.trim().split('\n').map(line => JSON.parse(line).value)
  const facts = replay(values, revision, now, expected)
  return compareLive(JSON.parse(readFileSync(join(dir, 'live.json'))), facts)
}

if (import.meta.main) {
  try {
    const head = execFileSync('git', ['rev-parse', 'HEAD'], { encoding: 'utf8' }).trim()
    if (process.env.GITHUB_ACTIONS) assert.equal(head, process.env.GITHUB_SHA)
    const result = compareFiles(process.argv[2], head, Math.floor(Date.now() / 1000), process.env.SEIKIKA_TRIAL_NATIVE)
    console.log('CI observations agree with Pages measurements and both coverage rules', result)
  } catch {
    console.error('Observation comparison failed. Check scope, time, roster, measurements and decisions.')
    process.exitCode = 1
  }
}
