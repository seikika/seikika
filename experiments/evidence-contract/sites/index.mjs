// Single-writer, observation-only deployment exercise. One new process per request.
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { generateKeyPairSync, sign } from 'node:crypto'
import { copyFileSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { canonical, digest, intent } from '../wire.mjs'

export const samples = [76, 82, 91].map((coverage, index) => ({
  meta: {
    source: 'urn:trial:coverage', id: 'sample-' + index, subject: 'lib',
    time: new Date(Date.UTC(2026, 0, 1, 0, index)).toISOString(),
    type: 'example.lines', mediaType: 'application/json', digest: digest(JSON.stringify({ coverage })),
  },
  facts: { coverage },
}))

const sites = [
  { name: 'Offline', backend: 'atomic rename', transport: 'file spool', threshold: 80, skew: 0 },
  { name: 'Pipeline', backend: 'SQLite', transport: 'stdin', threshold: 90, skew: 30 },
]
const hash = object => digest(JSON.stringify(object))
const seconds = sample => Math.floor(Date.parse(sample.meta.time) / 1000)
const producer = 'coverage'
const here = import.meta.dirname

function configure(site, observations) {
  const scope = [site.name, 'portal', 'repo', producer, hash(observations[0].meta.source), 'lines']
  const keys = [generateKeyPairSync('ed25519'), generateKeyPairSync('ed25519')]
  const trust = keys.map(({ publicKey }) => ({
    scope, producer, modes: ['observe'],
    key: publicKey.export({ format: 'der', type: 'spki' }).toString('base64'),
  }))
  const plans = observations.map(({ meta }, index) => ({
    minor: index === 1 ? 2 : 0, scope, subject: hash(meta.subject), task: hash([meta.type, meta.mediaType]),
    delivery: 'batch-' + index, generation: index + 1, mode: 'observe', drops: [],
    parts: [{ producer, measurement: hash([meta.source, meta.id]), ids: ['lib'] }],
  }))
  const policy = { trust, now: seconds(observations[2]) + site.skew, maxAge: 3600, minor: 2 }
  // Pin the original observation AND the scalar projection out of band.
  const pins = observations.map(sample => hash([hash(sample), seconds(sample), sample.facts.coverage]))
  const config = { plans, pins, threshold: site.threshold, policy }
  function deliver(index, { plan = plans[index], pin, value, signer = index === 0 ? 0 : 1 } = {}) {
    const sample = observations[index]
    const captured = seconds(sample)
    const body = canonical({
      version: [0, plan.minor], requires: [], intent: intent(plan), index: 0,
      status: 'complete', captured, extensions: { observation: pin ?? hash(sample) },
      rows: [{ id: 'lib', at: captured, value: value ?? sample.facts.coverage }],
    })
    const key = keys[signer].privateKey
    return { body, signature: sign(null, Buffer.from(body), key).toString('base64') }
  }
  return { config, deliver }
}

function run(site, observations, dir) {
  const { config, deliver } = configure(site, observations)
  const { plans, policy } = config
  const path = file => join(dir, file)
  const spool = site.transport === 'file spool'
  const command = spool ? [process.execPath, join(here, 'reader.mjs')] : ['python3', '-B', join(here, 'reader.py')]
  const store = path(spool ? 'journal.json' : 'journal.db')
  const events = []
  function invoke(index, packet, changes = {}, crash = '') {
    writeFileSync(path('config.json'), JSON.stringify({
      ...config, policy: { ...policy, ...changes }, index, crash,
    }))
    const input = JSON.stringify(packet ?? null)
    if (spool) writeFileSync(path('inbox.json'), input)
    const result = spawnSync(command[0], command.slice(1), {
      cwd: dir, input: spool ? undefined : input, encoding: 'utf8', timeout: 10000,
    })
    if (result.error) throw result.error
    if (crash) {
      assert.equal(result.signal, 'SIGKILL', result.stderr)
      assert.equal(result.stdout, '')
      events.push('crash')
      return
    }
    assert.equal(result.status, 0, result.stderr)
    const reply = JSON.parse(result.stdout)
    events.push(reply.status)
    return reply
  }
  const read = changes => invoke(null, null, changes)
  const [a, b, c] = plans.map((_, index) => deliver(index))
  const old = { minor: 0 }
  const rotated = { trust: policy.trust.slice(1) }
  const stale = { now: policy.now + policy.maxAge + 1 }
  const values = observations.map(sample => sample.facts.coverage)
  const verdicts = values.map(value => value >= site.threshold ? 'pass' : 'fail')

  // Correct signer, different destination. Correct plan, wrong observation. Gap.
  const other = { ...plans[0], scope: plans[0].scope.with(0, 'other') }
  assert.equal(invoke(0, deliver(0, { plan: other })).status, 'rejected')
  assert.equal(invoke(0, deliver(0, { pin: hash(observations[1]) })).status, 'rejected')
  assert.equal(invoke(0, deliver(0, { value: (values[0] + 1) % 101 })).status, 'rejected')
  assert.equal(invoke(1, b).status, 'gap')
  assert.equal(invoke(0, a, stale).status, 'rejected')
  assert.deepEqual(read().values, [])
  assert.equal(invoke(0, a, old).status, 'accepted')
  copyFileSync(store, path('backup'))
  assert.equal(invoke(1, b, old).status, 'rejected')

  invoke(1, b, {}, 'before')
  assert.deepEqual(read().values, values.slice(0, 1))
  invoke(1, b, {}, 'after')
  assert.deepEqual(read().values, values.slice(0, 2))
  assert.equal(invoke(1, b).status, 'retry')
  assert.deepEqual(read(old).values, [values[0], null])

  // Restore a quiescent store. The courier still has the complete signed batch.
  copyFileSync(path('backup'), store)
  const restored = read()
  assert.deepEqual(restored.values, values.slice(0, 1))
  assert.equal(invoke(2, c).status, 'gap')
  const replay = invoke(1, b)
  assert.equal(replay.status, 'accepted')
  assert.deepEqual(replay.values, values.slice(0, 2))
  assert.equal(invoke(2, c, old).status, 'accepted')
  const full = read()
  assert.deepEqual(full.values, values)
  assert.deepEqual(full.decisions, verdicts)
  assert.equal(invoke(0, a, rotated).status, 'rejected')
  const revoked = read(rotated)
  assert.deepEqual(revoked.values, values.with(0, null))
  assert.deepEqual(revoked.decisions, verdicts.with(0, 'unknown'))

  // A valid new signature on an old body cannot replace its original receipt.
  const signedAgain = deliver(0, { signer: 1 })
  assert.equal(signedAgain.body, a.body)
  assert.notEqual(signedAgain.signature, a.signature)
  const retry = invoke(0, signedAgain, rotated)
  assert.deepEqual(retry, { ...revoked, status: 'retry' })
  const restarted = read(rotated)
  assert.deepEqual(restarted, revoked)
  assert.deepEqual(read(stale).decisions, ['unknown', 'unknown', 'unknown'])
  return {
    ...site, accepted: full.values.length, values: full.values.join('/'),
    decisions: full.decisions.join('/'), revoked: revoked.decisions.join('/'),
    retryAfterRevocation: restarted.decisions[0],
    crashes: events.filter(e => e === 'crash').length, retries: events.filter(e => e === 'retry').length,
    rejected: events.filter(e => e === 'rejected').length, gaps: events.filter(e => e === 'gap').length,
    replayed: replay.values.length - restored.values.length,
  }
}

export async function exerciseSites(observations = samples) {
  assert.equal(observations.length, 3)
  const ids = new Set(observations.map(sample => sample.meta.id))
  assert.equal(ids.size, 3, 'duplicate observation')
  for (const key of ['source', 'subject', 'type', 'mediaType']) {
    assert(observations.every(sample => sample.meta[key] === observations[0].meta[key]), 'mixed streams')
  }
  const times = observations.map(seconds)
  assert(times[0] < times[1] && times[1] < times[2] && times[2] - times[0] <= 3570, 'clock window')
  return sites.map(site => {
    const dir = mkdtempSync(join(tmpdir(), 'evidence-site-'))
    try { return run(site, observations, dir) }
    finally { rmSync(dir, { recursive: true }) }
  })
}

if (import.meta.main) console.log(JSON.stringify(await exerciseSites()))
