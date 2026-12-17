// A deterministic scheduler around the experimental Ledger. Each trial owns its clock,
// grants, key pairs and stores. Seeds control the workload and order, never key material.
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { createPrivateKey, generateKeyPairSync, sign } from 'node:crypto'
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { Ledger } from './admission.mjs'
import { digest, intent } from './wire.mjs'
import { federation, hybrid, tenants } from './enterprise.mjs'
import { polling, webhooks } from './provider.mjs'

const scope = ['tenant', 'repo', 'root', 'ci', 'account', 'coverage']

function packet(plan, index, { captured, values }, key) {
  const rows = Object.entries(values).map(([id, value]) => ({ id, at: captured, value }))
  const body = JSON.stringify({
    version: [0, plan.minor], requires: [], intent: intent(plan), index,
    status: 'complete', captured, rows, extensions: {},
  })
  return { body, signature: sign(null, Buffer.from(body), key).toString('base64') }
}

class Trial {
  constructor(seed) {
    this.dir = mkdtempSync(join(tmpdir(), 'topologies-'))
    this.keys = new Map()
    this.dbs = new Set()
    this.now = 1000
    this.seed = seed
    this.trace = []
    this.stats = { executions: 0, deliveries: 0, samples: 0, rejected: 0, retries: 0 }
    this.value = seed % 101
  }

  store(file = ':memory:', minor = 2) {
    const db = new Ledger(file, { now: this.now, maxAge: 60, minor, trust: [] })
    this.dbs.add(db)
    return db
  }

  authorize(db, address = scope, producer = 'worker', modes = ['snapshot']) {
    if (!this.keys.has(producer)) this.keys.set(producer, generateKeyPairSync('ed25519'))
    db.policy.trust.push({ scope: address, producer, modes, key: this.keys.get(producer).publicKey })
  }

  run(values = { lib: this.value }, producer = 'worker') {
    const measurement = 'run-' + (++this.stats.executions)
    this.trace.push({ event: 'execute', ...this.stats, detail: producer + ' produced ' + measurement })
    return { values, producer, measurement, captured: this.now }
  }

  // Inventory can come from the scheduler instead of the returned findings.
  plan(sources, generation = 1, options = {}) {
    const parts = sources.map(({ producer, measurement, values }) =>
      ({ producer, measurement, ids: Object.keys(values) }))
    return {
      minor: 0, scope, subject: 'rev', task: digest('coverage-toolchain'),
      delivery: 'batch-' + generation, generation, mode: 'snapshot', parts, drops: [], ...options,
    }
  }

  sign(plan, sources) {
    return sources.map((source, i) => packet(plan, i, source, this.keys.get(source.producer).privateKey))
  }

  deliver(db, plan, packets) {
    const [tenant, portal, component] = plan.scope
    const detail = [plan.delivery, 'to', tenant, portal, 'for', component].join(' ')
    const count = db.samples(plan.scope)
    this.stats.deliveries++
    try {
      const result = db.accept(plan, packets.map(({ body, signature }) =>
        ({ body, signature: Buffer.from(signature, 'base64') })))
      if (result === 'retry') this.stats.retries++
      this.stats.samples += db.samples(plan.scope) - count
      this.trace.push({ event: result === 'retry' ? 'retry' : 'accept', ...this.stats, detail })
      return result
    } catch (error) {
      this.stats.rejected++
      this.trace.push({ event: 'reject', ...this.stats, detail })
      assert.equal(db.samples(plan.scope), count)
      throw error
    }
  }

  publish(db, source, generation = 1, options) {
    const plan = this.plan([source], generation, options)
    return this.deliver(db, plan, this.sign(plan, [source]))
  }

  close() {
    for (const db of this.dbs) db.close()
    rmSync(this.dir, { recursive: true })
  }
}

function local(t, db) {
  const source = t.run()
  t.publish(db, source)
  for (const threshold of [1, 80, 100]) {
    assert.equal(db.view(scope).lib >= threshold, t.value >= threshold)
  }
  assert.equal(db.history(scope).length, 1)
  return ['Three policy evaluations shared one execution']
}

function fileDelivery(t, db, kind) {
  // For artifact ingestion the producer ran outside this scenario.
  const source = kind === 'artifact'
    ? { producer: 'worker', measurement: 'prior-ci', captured: t.now - 10, values: { lib: 77 } }
    : t.run()
  const plan = t.plan([source])
  const file = join(t.dir, 'export.json')
  const bytes = JSON.stringify(t.sign(plan, [source]))
  writeFileSync(file, bytes)
  const replay = () => t.deliver(db, plan, JSON.parse(readFileSync(file)))
  if (kind === 'air-gap') {
    const damaged = JSON.parse(bytes)
    damaged[0].body = damaged[0].body.replace('complete', 'partial')
    writeFileSync(file, JSON.stringify(damaged))
    assert.throws(replay, /signature/)
    writeFileSync(file, bytes)
  }
  db.policy.now += 30
  replay()
  assert.deepEqual(db.view(scope), source.values)
  assert.equal(JSON.parse(db.history(scope)[0].bodies[0]).captured, source.captured)
  db.policy.now += 31
  assert.throws(replay, /stale/)
  assert.throws(() => db.view(scope), /stale/)
  return [...(kind === 'air-gap' ? ['Modified file rejected'] : []),
    'File round trip preserved observation time', 'Expired replay rejected']
}

function ci(t, db) {
  const run = t.run({ pass: 100, fail: 0 })
  const plan = t.plan([run])
  const packets = t.sign(plan, [run])
  assert.throws(() => t.deliver(db, { ...plan, subject: 'other-revision' }, packets))
  t.deliver(db, plan, packets)
  assert.equal(Math.min(...Object.values(db.view(scope))), 0)
  return ['Wrong revision rejected', 'A successful execution retained its failing measurement']
}

function shards(t, db, kind) {
  const jobs = kind === 'matrix' ? ['linux', 'windows', 'mac'] : ['a', 'b', 'c', 'd']
  const sources = jobs.map((id, i) => {
    t.authorize(db, scope, id)
    return t.run({ [id]: (t.value + i) % 101 }, id)
  })
  const parts = jobs.map((producer, i) => ({
    producer, ids: [producer], measurement: sources[i].measurement,
  }))
  const plan = t.plan(sources, 1, { parts })
  const packets = t.sign(plan, sources)
  const split = 1 + t.seed % (jobs.length - 1)
  const queue = [...packets.slice(split), ...packets.slice(0, split)]
  assert.throws(() => t.deliver(db, plan, queue.slice(1)))
  assert.deepEqual(db.view(scope), {})
  t.deliver(db, plan, queue)
  assert.deepEqual(db.view(scope), Object.assign({}, ...sources.map(s => s.values)))
  if (kind === 'distributed') assert.equal(t.deliver(db, plan, packets), 'retry')
  return ['Partial inventory rejected', 'Shard order ' + queue.map(p => JSON.parse(p.body).index).join(', '),
    ...(kind === 'distributed' ? ['Lost acknowledgement safely retried'] : [])]
}

function remote(t, db) {
  const source = t.run()
  const plan = t.plan([source])
  // The controller provisions a disposable worker key over stdin, never argv.
  const key = t.keys.get('worker').privateKey.export({ type: 'pkcs8', format: 'pem' })
  const input = JSON.stringify({ plan, key, captured: t.now, covered: t.value, total: 100 })
  const bytes = execFileSync(process.execPath, [import.meta.filename, '--worker'], { input, timeout: 10000 })
  t.deliver(db, plan, [JSON.parse(bytes)])
  assert.deepEqual(db.view(scope), source.values)
  return ['A separate worker process computed and signed the percentage']
}

function history(t, db) {
  const first = t.run({ lib: 75 })
  t.publish(db, first)
  t.publish(db, t.run({ lib: 95 }), 2, { subject: 'revision-2' })
  const { plan, signatures, bodies } = db.history(scope)[0]
  const replay = t.store()
  t.authorize(replay)
  // Revalidate the archived signed bytes in isolation. Never rewind the live ledger.
  replay.accept(plan, [{ body: bodies[0], signature: Buffer.from(signatures[0], 'base64') }])
  const previous = replay.view(scope).lib
  assert(previous >= 70 && previous < 80)
  assert.equal(db.view(scope).lib, 95)
  return ['Two thresholds applied to the archived observation', 'Live head unchanged']
}

export const scenarios = [
  ['local', 'Local developer', local],
  ['offline', 'Delayed offline publication', fileDelivery],
  ['ci', 'CI job', ci],
  ['matrix', 'Matrix CI', shards],
  ['distributed', 'Distributed CI', shards],
  ['remote', 'Remote worker', remote],
  ['artifact', 'CI artifact import', fileDelivery],
  ['polling', 'Paginated SaaS polling', polling],
  ['webhooks', 'SaaS webhooks', webhooks],
  ['federation', 'Federated publication', federation],
  ['multi-tenant', 'Multi-tenant hosting', tenants],
  ['history', 'Historical analysis', history],
  ['air-gap', 'Air-gapped transfer', fileDelivery],
  ['hybrid', 'Enterprise lifecycle', hybrid],
]

export async function simulate(seed = 1) {
  assert(Number.isInteger(seed) && seed >= 0 && seed <= 0xffffffff, 'expected uint32 seed')
  const results = []
  for (const [id, name, run] of scenarios) {
    const trial = new Trial(seed)
    try {
      const db = id === 'hybrid' ? null : trial.store()
      if (db) trial.authorize(db)
      const checks = await run(trial, db, id)
      results.push({ id, name, seed, ...trial.stats, checks, trace: trial.trace })
    } finally {
      trial.close()
    }
  }
  return results
}

if (import.meta.main) {
  if (process.argv[2] === '--worker') {
    const { plan, key, captured, covered, total } = JSON.parse(readFileSync(0))
    const values = { lib: Math.round(100 * covered / total) }
    console.log(JSON.stringify(packet(plan, 0, { values, captured }, createPrivateKey(key))))
  } else {
    console.log(JSON.stringify(await simulate(Number(process.argv[2] ?? 1))))
  }
}
