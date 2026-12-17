// Common semantic boundary for isolated trials. No file format or import API.
import assert from 'node:assert/strict'
import { hash } from 'node:crypto'
import { MIMEType } from 'node:util'

export const digest = bytes => hash('sha256', bytes)
const limit = 1024 * 1024

function bounded(bytes) {
  assert(Buffer.isBuffer(bytes) && bytes.length > 0 && bytes.length <= limit, 'outside lab size limit')
}

// Stand-in for a digest obtained independently of delivery. Never accept a
// sender's unverified digest as the expected value.
export function pin(original) {
  bounded(original)
  const expected = digest(original)
  return (bytes, parse, sidecar) => {
    bounded(bytes)
    if (sidecar !== undefined) bounded(sidecar)
    assert(digest(bytes) === expected, 'packet pin mismatch')
    return parse({ packet: bytes, sidecar })
  }
}

function portable(value, depth = 0) {
  assert(depth < 32)
  if (typeof value === 'number') assert(!Number.isInteger(value) || Number.isSafeInteger(value))
  if (typeof value === 'string') assert(value.isWellFormed())
  if (value && typeof value === 'object') {
    for (const [name, item] of Object.entries(value)) {
      assert(name.isWellFormed())
      portable(item, depth + 1)
    }
  }
}

export class Journal {
  #observations = new Map()

  get size() { return this.#observations.size }

  // Only for already authorized facts. Scope and type-specific meaning must
  // be checked by the caller. One instance per trust boundary.
  observe(observation) {
    const { meta, facts } = observation
    const { source, id, subject, type, time, mediaType, digest } = meta
    assert.deepEqual(observation, { meta: { source, id, subject, type, time, mediaType, digest }, facts })
    for (const field of Object.values(meta)) {
      assert(typeof field === 'string' && field.trim() && !/\p{Cc}/u.test(field))
    }
    assert(URL.canParse(source) && !/\s/u.test(source))
    assert(/^[\w-]+(?:\.[\w-]+)+$/.test(type))
    assert(/^\d{4}-/.test(time) && new Date(time).toISOString() === time)
    new MIMEType(mediaType)
    assert(/^[0-9a-f]{64}$/.test(digest))
    assert(facts && typeof facts === 'object' && !Array.isArray(facts) && Object.keys(facts).length)
    portable(observation)
    const copy = JSON.parse(JSON.stringify(observation))
    assert.deepEqual(copy, observation)
    const key = JSON.stringify([source, id])
    if (this.#observations.has(key)) {
      assert.deepEqual(copy, this.#observations.get(key), 'identity conflict')
      return 'retry'
    }
    this.#observations.set(key, copy)
    return 'accepted'
  }
}
