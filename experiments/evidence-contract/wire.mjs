// Experimental decoder. The scheduler supplies the plan independently of every packet.
import assert from 'node:assert/strict'
import { createHash, verify } from 'node:crypto'

export const digest = bytes => createHash('sha256').update(bytes).digest('hex')
export const intent = plan => digest('seikika-trial\n' + JSON.stringify(plan, (_, value) =>
  value && typeof value === 'object' && !Array.isArray(value)
    ? Object.fromEntries(Object.keys(value).sort().map(key => [key, value[key]])) : value))

function fields(value, names) {
  assert(value && typeof value === 'object' && !Array.isArray(value))
  const expected = names.split(' ')
  assert(Object.keys(value).length === expected.length && expected.every(key => Object.hasOwn(value, key)))
}

function label(value) {
  assert(typeof value === 'string' && /^[a-zA-Z0-9:_.-]{1,160}$/.test(value))
}

// The controller gathers each writer's and reader's supported draft minors.
export function negotiate(offers) {
  assert(offers.length >= 2)
  const minor = [1, 0].find(m => offers.every(set => Array.isArray(set) && set.includes(m)))
  assert(minor !== undefined, 'no common draft')
  return minor
}

function validate(plan) {
  assert([0, 1].includes(plan.minor))
  fields(plan, 'minor scope subject task delivery generation mode parts drops')
  assert(Array.isArray(plan.scope) && plan.scope.length === 6)
  plan.scope.forEach(label)
  label(plan.subject)
  label(plan.delivery)
  assert(typeof plan.task === 'string' && /^[a-f0-9]{64}$/.test(plan.task))
  assert(Number.isSafeInteger(plan.generation) && plan.generation > 0)
  assert(['observe', 'snapshot', 'upsert', 'delete'].includes(plan.mode))
  assert(Array.isArray(plan.parts) && plan.parts.length > 0 && plan.parts.length <= 32)
  const seen = new Set()
  for (const shard of plan.parts) {
    fields(shard, 'producer measurement ids')
    label(shard.measurement)
    label(shard.producer)
    assert(Array.isArray(shard.ids) && shard.ids.length <= 1000)
    for (const id of shard.ids) {
      label(id)
      assert(!seen.has(id), 'overlapping inventory')
      seen.add(id)
    }
  }
  assert(plan.mode === 'snapshot' || seen.size > 0)
  assert(Array.isArray(plan.drops) && plan.drops.length <= 32000)
  plan.drops.forEach(label)
}

// Deliberately narrow payload for the trial. Zero is a valid measurement.
function fresh(at, policy) {
  assert(Number.isSafeInteger(at) && at >= 0 && at <= policy.now && policy.now - at <= policy.maxAge,
    'stale or future observation')
}

function checkRows(plan, packet, policy) {
  fresh(packet.captured, policy)
  const { ids } = plan.parts[packet.index]
  const expected = new Set(ids)
  assert(Array.isArray(packet.rows) && packet.rows.length === ids.length)
  for (const { id, at, value, ...extra } of packet.rows) {
    assert(Object.keys(extra).length === 0)
    assert(expected.delete(id), 'unexpected subject')
    fresh(at, policy)
    assert(at <= packet.captured, 'row postdates capture')
    if (plan.mode === 'delete') assert(value === null)
    else assert(Number.isInteger(value) && value >= 0 && value <= 100)
  }
}

function decode(plan, binding, { body, signature }, policy) {
  assert(typeof body === 'string' && body.isWellFormed() && Buffer.byteLength(body) <= 1_048_576)
  const packet = JSON.parse(body)
  assert(JSON.stringify(packet) === body, 'noncompact or duplicate JSON')
  fields(packet, 'version requires intent index status captured rows extensions')
  const { version, requires, extensions, index } = packet
  assert(Array.isArray(version) && version.length === 2 && version[0] === 0)
  assert(version[1] === plan.minor && version[1] <= (policy.minor ?? 1), 'unsupported version')
  assert(Array.isArray(requires) && requires.length === 0)
  assert(extensions && typeof extensions === 'object' && !Array.isArray(extensions))
  assert(packet.intent === binding)
  assert(Number.isInteger(index) && index >= 0 && index < plan.parts.length)
  assert(signature instanceof Uint8Array && signature.length === 64)
  const allowed = policy.trust.some(grant =>
    grant.producer === plan.parts[index].producer && Array.isArray(grant.modes) && grant.modes.includes(plan.mode) &&
    JSON.stringify(grant.scope) === JSON.stringify(plan.scope) &&
    grant.key.asymmetricKeyType === 'ed25519' && verify(null, Buffer.from(body), grant.key, signature))
  assert(allowed, 'unauthorized producer or bad signature')
  assert(packet.status === 'complete')
  checkRows(plan, packet, policy)
  return packet
}

export function verifyBatch(plan, parts, policy) {
  validate(plan)
  assert(Number.isSafeInteger(policy.now) && policy.now >= 0)
  assert(Number.isSafeInteger(policy.maxAge) && policy.maxAge >= 0)
  assert.equal(parts.length, plan.parts.length)
  const binding = intent(plan)
  const ordered = new Map()
  for (const part of parts) {
    const packet = decode(plan, binding, part, policy)
    assert(!ordered.has(packet.index), 'duplicate part')
    ordered.set(packet.index, { body: part.body, signature: Buffer.from(part.signature),
      rows: packet.rows, captured: packet.captured })
  }
  return plan.parts.map((_, index) => ordered.get(index))
}
