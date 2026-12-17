// Disposable reference implementation. All plans and grants come from a trusted controller.
import assert from 'node:assert/strict'
import { DatabaseSync } from 'node:sqlite'
import { digest, intent, verifyBatch } from './wire.mjs'

export function apply(state, plan, parts, replay = false) {
  if (plan.mode === 'observe') {
    assert(!plan.drops.length)
    return
  }
  const { view } = state
  const rows = parts.flatMap(p => p.rows)
  const ids = new Set(rows.map(row => row.id))
  const snapshot = plan.mode === 'snapshot'
  const lineage = JSON.stringify([plan.subject, plan.task])
  assert(snapshot || !state.lineage || state.lineage === lineage, 'incompatible lineage')
  state.lineage = lineage
  const removals = [...view.keys()].filter(id =>
    (snapshot && !ids.has(id)) || (plan.mode === 'delete' && ids.has(id)))
  if (!replay || !snapshot) {
    const drops = new Set(plan.drops)
    assert(drops.size === plan.drops.length && drops.size === removals.length &&
      removals.every(id => drops.has(id)), 'unapproved drops')
  }
  if (plan.mode === 'delete') assert.equal(removals.length, ids.size)
  assert(parts.every(p => p.captured >= state.captured), 'older capture')
  state.captured = Math.max(...parts.map(p => p.captured))
  // Omitted IDs use the snapshot clock, even when folding without a restart.
  const times = snapshot ? new Map() : state.times
  for (const row of rows) {
    const floor = state.times.get(row.id) ?? state.inventory ?? 0
    assert(row.at >= floor, 'older measurement')
    times.set(row.id, row.at)
    view.set(row.id, row.value)
  }
  state.times = times
  if (snapshot) state.inventory = state.captured
  for (const id of removals) view.delete(id)
  assert(view.size <= 32000, 'snapshot capacity exceeded')
}

function unpack(row, address) {
  assert(row.payload, 'missing batch')
  const entry = JSON.parse(row.payload)
  const { plan, bodies } = entry
  assert(JSON.stringify(plan.scope) === address && plan.mode === row.mode &&
    plan.delivery === row.delivery && plan.generation === row.generation &&
    digest(JSON.stringify(bodies)) === row.fingerprint &&
    bodies.every(b => JSON.parse(b).intent === intent(plan)), 'inconsistent archive')
  return entry
}

export class Ledger {
  #db

  constructor(path, policy) {
    this.policy = policy
    this.#db = new DatabaseSync(path)
    this.#db.exec(`CREATE TABLE IF NOT EXISTS batches(
      scope TEXT, generation INTEGER, delivery TEXT, fingerprint TEXT, mode TEXT, payload TEXT, samples INTEGER,
      PRIMARY KEY(scope, generation), UNIQUE(scope, delivery));
      CREATE TABLE IF NOT EXISTS samples(
        scope TEXT, producer TEXT, measurement TEXT, fingerprint TEXT,
        PRIMARY KEY(scope, producer, measurement))`)
  }

  close() { this.#db.close() }

  #write(fn) {
    this.#db.exec('BEGIN IMMEDIATE')
    try {
      const result = fn()
      this.#db.exec('COMMIT')
      return result
    } catch (error) {
      this.#db.exec('ROLLBACK')
      throw error
    }
  }

  // A delivery can re-partition one producer measurement without creating a new sample.
  #record(scope, plan, ordered) {
    const groups = new Map()
    for (const [index, { producer, measurement }] of plan.parts.entries()) {
      const key = JSON.stringify([producer, measurement])
      const { captured, rows } = ordered[index]
      if (!groups.has(key)) groups.set(key, { captured, rows: [] })
      const group = groups.get(key)
      assert.equal(group.captured, captured, 'inconsistent measurement time')
      group.rows.push(...rows.map(({ id, at, value }) => [id, at, value]))
    }
    for (const [key, { captured, rows }] of groups) {
      const [producer, measurement] = JSON.parse(key)
      rows.sort(([a], [b]) => a < b ? -1 : a > b ? 1 : 0)
      const fingerprint = digest(JSON.stringify([plan.subject, plan.task, captured, rows]))
      this.#db.prepare('INSERT OR IGNORE INTO samples VALUES (?,?,?,?)')
        .run(scope, producer, measurement, fingerprint)
      const stored = this.#db.prepare('SELECT fingerprint FROM samples WHERE scope=? AND producer=? AND measurement=?')
        .get(scope, producer, measurement)
      assert.equal(stored.fingerprint, fingerprint, 'conflicting measurement')
    }
  }

  samples(scope) {
    return this.#db.prepare('SELECT count(*) AS n FROM samples WHERE scope=?').get(JSON.stringify(scope)).n
  }

  #head(address) {
    const row = this.#db.prepare(`SELECT generation, samples FROM batches
      WHERE scope=? ORDER BY generation DESC LIMIT 1`).get(address)
    const { count } = this.#db.prepare('SELECT count(*) AS count FROM samples WHERE scope=?').get(address)
    assert.equal(row?.samples ?? 0, count, 'missing measurements')
    return row?.generation ?? 0
  }

  accept(plan, packets, beforeCommit = () => {}) {
    const ordered = verifyBatch(plan, packets, this.policy)
    const bodies = ordered.map(p => p.body)
    const signatures = ordered.map(p => p.signature.toString('base64'))
    const fingerprint = digest(JSON.stringify(bodies))
    const payload = JSON.stringify({ plan, bodies, signatures })
    const scope = JSON.stringify(plan.scope)
    return this.#write(() => {
      const generation = this.#head(scope)
      const prior = this.#db.prepare('SELECT fingerprint FROM batches WHERE scope=? AND delivery=?')
        .get(scope, plan.delivery)
      if (prior) {
        assert.equal(prior.fingerprint, fingerprint, 'delivery conflict')
        return 'retry'
      }
      assert.equal(plan.generation, generation + 1, 'unexpected generation')
      const delta = ['upsert', 'delete'].includes(plan.mode)
      const state = this.#project(scope, delta)
      if (delta) assert(state.depth < 32, 'full snapshot required')
      apply(state, plan, ordered)
      this.#record(scope, plan, ordered)
      this.#db.prepare('INSERT INTO batches VALUES (?,?,?,?,?,?,?)')
        .run(scope, plan.generation, plan.delivery, fingerprint, plan.mode, payload, this.samples(plan.scope))
      beforeCommit()
      return 'accepted'
    })
  }

  // Operator audit access only. Retain the delivery and digest after logical payload expiry.
  history(scope) {
    const address = JSON.stringify(scope)
    return this.#db.prepare(`SELECT * FROM batches
      WHERE scope=? AND payload IS NOT NULL ORDER BY generation`)
      .all(address).map(row => unpack(row, address))
  }

  #project(address, revalidate) {
    const state = { view: new Map(), times: new Map(), captured: 0, depth: 0 }
    const rows = this.#db.prepare(`SELECT * FROM batches WHERE scope=? AND generation >=
      coalesce((SELECT max(generation) FROM batches WHERE scope=? AND mode='snapshot'),1)
      ORDER BY generation`).iterate(address, address)
    let next = 1
    for (const row of rows) {
      if (row.mode === 'snapshot') next = row.generation
      assert(row.generation === next++, 'missing generation')
      if (row.mode === 'observe') {
        if (row.payload !== null) unpack(row, address)
        continue
      }
      const { plan, bodies, signatures } = unpack(row, address)
      const packets = bodies.map((body, i) => ({ body, signature: Buffer.from(signatures[i], 'base64') }))
      const parts = revalidate ? verifyBatch(plan, packets, this.policy) : bodies.map(b => JSON.parse(b))
      apply(state, plan, parts, true)
      state.depth++
    }
    return state
  }

  view(scope) {
    const address = JSON.stringify(scope)
    this.#head(address)
    return Object.fromEntries(this.#project(address, true).view)
  }

  prune(scope) {
    const address = JSON.stringify(scope)
    this.#write(() => {
      this.view(scope)
      this.#db.prepare(`UPDATE batches SET payload=NULL WHERE scope=? AND (mode='observe' OR
        generation < (SELECT max(generation) FROM batches WHERE scope=? AND mode='snapshot'))`)
        .run(address, address)
    })
  }
}
