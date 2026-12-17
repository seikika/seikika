// Restricted CloudEvents 1.0 structured JSON. Only the producer sees the source bytes.
// https://github.com/cloudevents/spec/blob/v1.0.2/cloudevents/formats/json-format.md
import assert from 'node:assert/strict'
import { hash } from 'node:crypto'

function event(meta, facts) {
  const { source, id, subject, time, type, mediaType, digest } = meta
  assert.deepEqual(meta, { source, id, subject, time, type, mediaType, digest })
  for (const value of [source, id, subject, time, type, mediaType, digest]) {
    assert(typeof value === 'string' && value.length && value.isWellFormed())
    assert(!/[\x00-\x1f\x7f-\x9f]/.test(value))
  }
  assert(URL.canParse(source) && !/\s/.test(source))
  assert(/^\d{4}-/.test(time) && new Date(time).toISOString() === time)
  assert(/^[\w-]+(?:\.[\w-]+)+$/.test(type))
  assert(/^[^/\s]+\/[^/\s;]+(;.*)?$/.test(mediaType))
  assert(/^[a-f0-9]{64}$/.test(digest))
  assert(facts && typeof facts === 'object' && !Array.isArray(facts))
  return {
    specversion: '1.0', source, id, subject, time, type, datacontenttype: 'application/json',
    data: { mediaType, digest, facts },
  }
}

export function encode({ meta, facts, native }) {
  assert.equal(meta.digest, hash('sha256', native))
  const payload = event(meta, facts)
  const packet = Buffer.from(JSON.stringify(payload))
  assert.deepEqual(JSON.parse(packet), payload)
  return { packet }
}

export function decode({ packet, sidecar }) {
  assert(Buffer.isBuffer(packet) && sidecar === undefined)
  const { source, id, subject, time, type, data: { mediaType, digest, facts } } = JSON.parse(packet)
  const meta = { source, id, subject, time, type, mediaType, digest }
  // Exact lab encoding rejects duplicate fields and unknown extensions.
  assert(packet.equals(Buffer.from(JSON.stringify(event(meta, facts)))))
  return { meta, facts }
}

export function challenge(input) {
  const { packet } = encode(input)
  const original = JSON.parse(packet)
  const wrap = value => ({ packet: Buffer.from(JSON.stringify(value)) })
  assert.throws(() => encode({ ...input, native: Buffer.concat([input.native, Buffer.from('!')]) }))
  assert.throws(() => encode({ ...input, meta: { ...input.meta, delete: true } }))
  assert.throws(() => decode({ packet: Buffer.from('{"id":"duplicate",' + packet.toString().slice(1)) }))
  for (const patch of [
    { specversion: '2.0' }, { source: '../account' }, { time: 'yesterday' }, { delete: true },
    { data: { ...original.data, digest: 'missing' } }, { data: { ...original.data, facts: [] } },
  ]) assert.throws(() => decode(wrap({ ...original, ...patch })))

  // A digest alone cannot authenticate a projection. Admission must pin the event
  // separately and trust the normalizer even when it can verify the transport.
  const replacement = { ...input.facts, changed: input.facts.changed !== true }
  const rewritten = wrap({ ...original, data: { ...original.data, facts: replacement } })
  assert.deepEqual(decode(rewritten), { meta: input.meta, facts: replacement })
}
